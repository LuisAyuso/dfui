use std::path::PathBuf;
use std::process::ExitCode;

use dfui::widgets::Store;
use dfui_composer::Composer;
use dfui_composer::doc::Document;
use dfui_composer::editor::Editor;
use dfui_composer::export::export;

const USAGE: &str = "usage: dfui-composer [layout.json] | dfui-composer --export <layout.json>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => open("layout.json"),
        ["--export", path] => print(path),
        [path] if !path.starts_with('-') => open(path),
        _ => Err(USAGE.into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &str) -> Result<Document, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Document::from_json(&s).map_err(|e| format!("{path}: {e}"))
}

fn print(path: &str) -> Result<(), String> {
    print!("{}", export(&read(path)?));
    Ok(())
}

fn open(path: &str) -> Result<(), String> {
    // A file that isn't there yet is made by the first save.
    let doc = match std::fs::exists(path) {
        Ok(false) => Document::new(),
        _ => read(path)?,
    };
    // Saving writes the code beside it, which must not be the document.
    if PathBuf::from(path).extension().is_some_and(|e| e == "rs") {
        return Err("name the document something other than .rs".into());
    }
    dfui::run(Composer(Store::new(Editor::new(doc, path.into()))));
    Ok(())
}
