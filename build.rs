//! Windows の exe にアイコンを埋め込む（エクスプローラーやタスクバーに表示される）

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/shibori.ico");

    // build.rs はビルドする側（ホスト）で動くので、作る exe（ターゲット）が Windows かどうかで判断する
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/shibori.ico");
        res.compile().expect("アイコンの埋め込みに失敗しました");
    }
}
