fn main() -> anyhow::Result<()> {
    compile_gresources()?;

    #[cfg(windows)]
    compile_icon_winres()?;

    Ok(())
}

#[cfg(windows)]
fn compile_icon_winres() -> anyhow::Result<()> {
    use anyhow::Context;

    let mut res = winresource::WindowsResource::new();
    println!("cargo:rerun-if-changed=data/icons/rnote.ico");
    res.set("CompanyName", "欧拉老师");
    res.set("OriginalFileName", "OlaWhiteboard.exe");
    res.set("ProductName", "欧拉白板");
    res.set("FileDescription", "欧拉白板");
    res.set_icon("./data/icons/rnote.ico");
    res.compile()
        .context("Failed to compile winresource resource")
}

fn compile_gresources() -> anyhow::Result<()> {
    glib_build_tools::compile_resources(
        &["data"],
        "data/resources.gresource.xml",
        "compiled.gresource",
    );
    Ok(())
}
