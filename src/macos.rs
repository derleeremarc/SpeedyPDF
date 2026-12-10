//! macOS-Integration:
//! - PDFs aus dem Finder öffnen (Doppelklick, „Öffnen mit“, aufs Dock-Symbol ziehen):
//!   macOS schickt dafür ein Apple Event statt Kommandozeilen-Argumenten.
//! - ⌘Q fragt bei ungespeicherten Änderungen nach (statt die App sofort zu beenden).
//! - Systemsprache.
//! - Drucken über PDFKit: der macOS-Druckdialog bringt die Vorschau gleich mit.

use crate::i18n::t;
use crate::platform::{self, Event, Purpose};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSApplicationWillFinishLaunchingNotification, NSPrintInfo, NSPrintPanelOptions};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSData, NSLocale, NSNotification, NSNotificationCenter, NSString};
use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

/// Vierzeichen-Code der Apple Events, z. B. `b"odoc"`.
const fn four(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "SpeedyPDFMacHandler"]
    struct Handler;

    impl Handler {
        /// Apple Event „Dokumente öffnen“ (kAEOpenDocuments).
        #[unsafe(method(openDocuments:withReply:))]
        fn open_documents(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let Some(list) = event.paramDescriptorForKeyword(four(b"----")) else { return };
            let n = list.numberOfItems();
            let urls: Vec<_> = if n > 0 {
                (1..=n).filter_map(|i| list.descriptorAtIndex(i)).filter_map(|d| d.fileURLValue()).collect()
            } else {
                list.fileURLValue().into_iter().collect()
            };
            for url in urls {
                if let Some(path) = url.path() {
                    platform::open_path(std::path::Path::new(&path.to_string()), Purpose::Open);
                }
            }
            platform::push(Event::Focus);
        }

        /// Menü „SpeedyPDF beenden“ (⌘Q): wie das Schliessen des Fensters behandeln,
        /// damit ungespeicherte Änderungen nicht verloren gehen.
        #[unsafe(method(speedyQuit:))]
        fn speedy_quit(&self, _sender: Option<&AnyObject>) {
            platform::push(Event::Quit);
        }
    }
);

static HANDLER: AtomicPtr<Handler> = AtomicPtr::new(std::ptr::null_mut());

/// Einziges Handler-Objekt (lebt bis zum Programmende).
fn handler() -> &'static Handler {
    let p = HANDLER.load(Ordering::Acquire);
    if !p.is_null() {
        return unsafe { &*p };
    }
    let h: Retained<Handler> = unsafe { msg_send![Handler::alloc(), init] };
    let raw = Retained::into_raw(h);
    match HANDLER.compare_exchange(std::ptr::null_mut(), raw, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => unsafe { &*raw },
        Err(existing) => {
            drop(unsafe { Retained::from_raw(raw) });
            unsafe { &*existing }
        }
    }
}

/// Vor dem Start von eframe aufrufen. Den Apple-Event-Handler setzen wir erst, wenn
/// NSApplication den Start abschliesst – sonst überschreibt AppKit ihn mit seinem eigenen.
pub fn install() {
    let block = RcBlock::new(|_: NonNull<NSNotification>| {
        let obj: &AnyObject = handler();
        unsafe {
            NSAppleEventManager::sharedAppleEventManager().setEventHandler_andSelector_forEventClass_andEventID(
                obj,
                sel!(openDocuments:withReply:),
                four(b"aevt"),
                four(b"odoc"),
            );
        }
    });
    let center = NSNotificationCenter::defaultCenter();
    let token = unsafe { center.addObserverForName_object_queue_usingBlock(Some(NSApplicationWillFinishLaunchingNotification), None, None, &block) };
    // Beobachter bleibt bis zum Programmende aktiv
    std::mem::forget(token);
}

/// Den Menüpunkt „Beenden“ (von winit angelegt) auf unseren Handler umbiegen.
/// Jedes Bild aufrufen – tut nach dem ersten Erfolg nichts mehr.
pub fn fix_quit_menu() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let Some(menu) = app.mainMenu() else { return };
    for top in menu.itemArray().iter() {
        let Some(sub) = top.submenu() else { continue };
        for item in sub.itemArray().iter() {
            if item.action() == Some(sel!(terminate:)) {
                let obj: &AnyObject = handler();
                unsafe {
                    item.setTarget(Some(obj));
                    item.setAction(Some(sel!(speedyQuit:)));
                }
                DONE.store(true, Ordering::Relaxed);
                return;
            }
        }
    }
}

/// Ist Deutsch die bevorzugte Sprache (Systemeinstellungen → Sprache & Region)?
pub fn prefers_german() -> bool {
    NSLocale::preferredLanguages().firstObject().map(|l| l.to_string().starts_with("de")).unwrap_or(false)
}

/// PDF mit dem macOS-Druckdialog drucken (Druckerwahl, Seiten, Kopien, Vorschau).
/// Blockiert, bis der Dialog geschlossen und der Auftrag übergeben ist.
pub fn print_pdf(bytes: &[u8], password: Option<&str>, title: &str) -> Result<(), String> {
    let fail = || t("Das Dokument konnte nicht gedruckt werden.", "The document could not be printed.").to_string();
    let mtm = MainThreadMarker::new().ok_or_else(fail)?;
    let data = NSData::with_bytes(bytes);
    let doc = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) }.ok_or_else(fail)?;
    if unsafe { doc.isLocked() } {
        let unlocked = password.is_some_and(|p| unsafe { doc.unlockWithPassword(&NSString::from_str(p)) });
        if !unlocked {
            return Err(fail());
        }
    }
    // gemeinsame Druckeinstellungen: Drucker und Papier bleiben bis zum nächsten Mal erhalten
    let info = NSPrintInfo::sharedPrintInfo();
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    info.setHorizontallyCentered(true);
    info.setVerticallyCentered(true);
    let op = unsafe { doc.printOperationForPrintInfo_scalingMode_autoRotate(Some(&info), PDFPrintScalingMode::PageScaleDownToFit, true, mtm) }
        .ok_or_else(fail)?;
    op.setJobTitle(Some(&NSString::from_str(title)));
    op.setShowsPrintPanel(true);
    op.setShowsProgressPanel(true);
    op.printPanel().setOptions(
        NSPrintPanelOptions::ShowsCopies
            | NSPrintPanelOptions::ShowsPageRange
            | NSPrintPanelOptions::ShowsPaperSize
            | NSPrintPanelOptions::ShowsOrientation
            | NSPrintPanelOptions::ShowsScaling
            | NSPrintPanelOptions::ShowsPreview,
    );
    op.runOperation();
    Ok(())
}
