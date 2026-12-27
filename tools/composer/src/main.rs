use std::path::Path;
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
        [] => {
            run(Document::new(), None);
            Ok(())
        }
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

fn print(path: &str) -> Result<(), String> {
    print!("{}", export(&Document::read(Path::new(path))?));
    Ok(())
}

fn open(path: &str) -> Result<(), String> {
    let path = Path::new(path);
    // A file that isn't there yet is made by the first save.
    let doc = match std::fs::exists(path) {
        Ok(false) => Document::new(),
        _ => Document::read(path)?,
    };
    run(doc, Some(path));
    Ok(())
}

fn run(doc: Document, path: Option<&Path>) {
    let editor = Editor::new(doc, path.map(Path::to_owned));
    dfui::run(Composer(Store::new(editor)));
}
