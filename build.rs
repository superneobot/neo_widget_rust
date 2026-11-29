use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    if let Err(error) = compile_resources() {
        panic!("failed to compile Windows application resources: {error}");
    }
}

fn compile_resources() -> Result<(), String> {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("missing CARGO_MANIFEST_DIR")?);
    let local_icon = manifest_dir.join("assets").join("neowidget.ico");
    let sibling_icon = manifest_dir.join("..").join("assets").join("neowidget.ico");
    let icon = if local_icon.is_file() {
        local_icon
    } else {
        sibling_icon
    };
    if !icon.is_file() {
        return Err(format!("icon file not found: {}", icon.display()));
    }
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=build.rs");

    let rc = find_resource_compiler()
        .ok_or("could not find rc.exe in Windows Kits 10; install the Windows SDK or set RC")?;
    let (version_dir, kit_root) = sdk_paths(&rc)?;
    let version = version_dir
        .file_name()
        .ok_or("invalid Windows SDK version path")?;
    let include_dir = kit_root.join("Include").join(version);

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?);
    let rc_file = out_dir.join("neowidget_resources.rc");
    let res_file = out_dir.join("neowidget_resources.res");
    let icon_path = icon.display().to_string().replace('\\', "/");
    let resource_script = format!(
        r#"#include <windows.h>
1 ICON "{icon_path}"

VS_VERSION_INFO VERSIONINFO
 FILEVERSION 0,1,0,0
 PRODUCTVERSION 0,1,0,0
 FILEFLAGSMASK 0x3fL
 FILEFLAGS 0
 FILEOS VOS_NT_WINDOWS32
 FILETYPE VFT_APP
 FILESUBTYPE 0
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "neobot\0"
            VALUE "FileDescription", "NeoWidget desktop widgets\0"
            VALUE "FileVersion", "0.1.0.0\0"
            VALUE "InternalName", "neowidget\0"
            VALUE "OriginalFilename", "neowidget.exe\0"
            VALUE "ProductName", "NeoWidget\0"
            VALUE "ProductVersion", "0.1.0.0\0"
            VALUE "Comments", "Created by neobot\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    fs::write(&rc_file, resource_script).map_err(|error| error.to_string())?;

    let mut command = Command::new(&rc);
    command.arg("/nologo");
    for subdir in ["um", "shared", "winrt", "ucrt"] {
        let path = include_dir.join(subdir);
        if path.is_dir() {
            command.arg("/I").arg(path);
        }
    }
    let output = command
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .output()
        .map_err(|error| format!("could not launch {}: {error}", rc.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    println!("cargo:rustc-link-arg-bins={}", res_file.display());
    Ok(())
}

fn find_resource_compiler() -> Option<PathBuf> {
    if let Some(rc) = env::var_os("RC").map(PathBuf::from) {
        if rc.is_file() {
            return Some(rc);
        }
    }

    let program_files = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let kit_bin = program_files.join("Windows Kits").join("10").join("bin");
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let arch = match target_arch.as_str() {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x64",
    };

    let mut versions: Vec<PathBuf> = fs::read_dir(kit_bin)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort();
    versions.into_iter().rev().find_map(|version| {
        let candidate = version.join(arch).join("rc.exe");
        candidate.is_file().then_some(candidate)
    })
}

fn sdk_paths(rc: &Path) -> Result<(PathBuf, PathBuf), String> {
    let version_dir = rc
        .parent()
        .and_then(Path::parent)
        .ok_or("invalid rc.exe path")?
        .to_path_buf();
    let kit_root = version_dir
        .parent()
        .and_then(Path::parent)
        .ok_or("invalid Windows Kits path")?
        .to_path_buf();
    Ok((version_dir, kit_root))
}
