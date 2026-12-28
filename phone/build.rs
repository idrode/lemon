use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let pages = [
        "Main", "Search", "Library", "Collection", "Player", "Queue", "Lyrics", "MiniBar", "SongRow",
        "SongMenu", "GroupRow", "Cover", "Seek", "IconButton", "Chip", "Toast", "Sym", "T",
    ];
    let mut files: Vec<QmlFile> = pages.iter().map(|p| QmlFile::from(format!("qml/{p}.qml"))).collect();
    files.push(QmlFile::from("qml/Theme.qml").singleton(true));
    CxxQtBuilder::new_qml_module(QmlModule::new("LemonUi").qml_files(files))
        .qt_module("Quick")
        .files(["src/ui.rs"])
        .build();
}
