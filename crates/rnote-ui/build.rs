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
    // The fourth Windows version component distinguishes classroom packages on the same upstream release.
    let revision = 1_u64;
    let version = (env!("CARGO_PKG_VERSION_MAJOR").parse::<u64>()? << 48)
        | (env!("CARGO_PKG_VERSION_MINOR").parse::<u64>()? << 32)
        | (env!("CARGO_PKG_VERSION_PATCH").parse::<u64>()? << 16)
        | revision;
    let display_version = format!("{}.{revision}", env!("CARGO_PKG_VERSION"));
    res.set_version_info(winresource::VersionInfo::FILEVERSION, version);
    res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, version);
    res.set("FileVersion", &display_version);
    res.set("ProductVersion", &display_version);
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
