//! Fichiers déposés dans la fenêtre.
//!
//! Une page web ne connaît pas l'emplacement des fichiers qu'on y dépose. WebView2 le donne à l'app
//! quand la page lui transmet ces fichiers (`postMessageWithAdditionalObjects`, voir src/ui/drop.ts).
//! Le dépôt géré par Tauri ferait la même chose, mais il empêcherait de déposer un lien.

use tauri::{AppHandle, Emitter, WebviewWindow};
use webview2_com::{
    take_pwstr,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2},
    WebMessageReceivedEventHandler,
};
use windows_core::{Interface, PWSTR};

pub fn listen(app: &AppHandle, window: &WebviewWindow) {
    let app = app.clone();
    let result = window.with_webview(move |webview| {
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args.and_then(|a| a.cast::<ICoreWebView2WebMessageReceivedEventArgs2>().ok()) else { return Ok(()) };
            // SAFETY : objets fournis par WebView2, valides pendant cet appel.
            let paths = unsafe { paths(&args) }.unwrap_or_default();
            if !paths.is_empty() {
                let _ = app.emit("files-dropped", paths);
            }
            Ok(())
        }));
        // SAFETY : appelé sur le fil de la fenêtre, comme WebView2 le demande.
        let added = unsafe {
            webview.controller().CoreWebView2().and_then(|core| {
                let mut token = 0;
                core.add_WebMessageReceived(&handler, &mut token)
            })
        };
        if let Err(error) = added {
            eprintln!("dépôt de fichiers : {error}");
        }
    });
    if let Err(error) = result {
        eprintln!("dépôt de fichiers : {error}");
    }
}

unsafe fn paths(args: &ICoreWebView2WebMessageReceivedEventArgs2) -> windows_core::Result<Vec<String>> {
    let objects = args.AdditionalObjects()?;
    let mut count = 0;
    objects.Count(&mut count)?;
    let mut paths = Vec::new();
    for i in 0..count {
        if let Ok(file) = objects.GetValueAtIndex(i)?.cast::<ICoreWebView2File>() {
            let mut path = PWSTR::null();
            file.Path(&mut path)?;
            paths.push(take_pwstr(path));
        }
    }
    Ok(paths)
}
