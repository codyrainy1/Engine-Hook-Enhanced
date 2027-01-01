//! The Microsoft, AMD and NVIDIA libraries EngineHook is built with: the one list of
//! their versions and hashes, and the download of what `vendor/` lacks.
//!
//! Only this crate's build script downloads. It hands the list of files that
//! belong beside `enginehook.exe` to the app's build script, which cargo runs
//! after it. `vendor/` is outside `target/`, so `cargo clean` leaves it.
//!
//! No crate is needed for this: `curl` downloads, and the system's own tools
//! unpack and hash (Windows: `tar`, `certutil`; Linux: `unzip`, `sha256sum`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One download: a zip archive and the files taken from it.
pub struct Library {
    pub name: &'static str,
    pub licence: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    /// The cargo feature that needs it; `None`: every build.
    pub feature: Option<&'static str>,
    /// Its folder in `vendor/`.
    pub folder: &'static str,
    pub files: &'static [File],
}

pub struct File {
    /// The path in the archive. A `*` at the end stands for any ending.
    pub member: &'static str,
    /// The path in the library's folder.
    pub path: &'static str,
    pub sha256: &'static str,
    /// The path beside `enginehook.exe`; `None`: only the build uses it.
    pub beside: Option<&'static str>,
}

const fn file(member: &'static str, path: &'static str, sha256: &'static str, beside: Option<&'static str>) -> File {
    File { member, path, sha256, beside }
}

pub const LIBRARIES: &[Library] = &[
    // The Direct3D 12 runtime (`AGILITY_SDK` in the app's main.rs).
    Library {
        name: "Microsoft.Direct3D.D3D12 1.621.0",
        licence: "Microsoft Software License Terms, https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.621.0/License",
        url: "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.621.0",
        sha256: "560fb6b1904812529fb505a71840674ec1f34bbe48fba47729170370cdaf0141",
        feature: None,
        folder: "agility-sdk",
        files: &[
            file("build/native/bin/x64/D3D12Core.dll", "pkg/build/native/bin/x64/D3D12Core.dll", "156098a8827828f378fc62d1a148b44cd062429e7dec14f109540f7b5b2048df", Some("D3D12/D3D12Core.dll")),
            file("build/native/bin/x64/d3d12SDKLayers.dll", "pkg/build/native/bin/x64/d3d12SDKLayers.dll", "c88965578df1e99c12beb178c77aee0c0359c85f0f50e506cb08afe12ec10cdd", Some("D3D12/d3d12SDKLayers.dll")),
            file("LICENSE.txt", "pkg/LICENSE.txt", "c30b054818f141f016901bbb6260069bed3bdb0ee30bbad52f389258ec1a50af", Some("licenses/D3D12/LICENSE.txt")),
        ],
    },
    // Reads the converted game data, and its GDeflate codec.
    Library {
        name: "Microsoft.Direct3D.DirectStorage 1.4.0",
        licence: "Microsoft Software License Terms, https://www.nuget.org/packages/Microsoft.Direct3D.DirectStorage/1.4.0/License",
        url: "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.DirectStorage/1.4.0",
        sha256: "0838e7f71b14acfbd1ac7ecc5e943f6c95e4f4e679e8a67f8ff6e7c102414321",
        feature: None,
        folder: "directstorage",
        files: &[
            file("native/bin/x64/dstorage.dll", "pkg/native/bin/x64/dstorage.dll", "7f8d110fff4aaba15ba50135daf0584faa098942dc24f5853abfc66bd617e19d", Some("dstorage.dll")),
            file("native/bin/x64/dstoragecore.dll", "pkg/native/bin/x64/dstoragecore.dll", "7a5d3c9b5dee9ac9ac10af6761f5bb46b498f57c45b87bfa50aaf95210490cd8", Some("dstoragecore.dll")),
            file("LICENSE.txt", "pkg/LICENSE.txt", "bb689acff3c600d66216dab91dfcec34016cb0b7dffd7a19bd8b761df7932803", Some("licenses/DirectStorage/LICENSE.txt")),
            file("NOTICES.txt", "pkg/NOTICES.txt", "f4fa68f4ac01bc7ec29c589fb819225f0c360f710ee53d6066c356f2b18cdd90", Some("licenses/DirectStorage/NOTICES.txt")),
        ],
    },
    // The shader compiler. Only the build uses it.
    Library {
        name: "Microsoft.Direct3D.DXC 1.10.2611.19",
        licence: "Microsoft Software License Terms, LLVM and MIT licences, https://www.nuget.org/packages/Microsoft.Direct3D.DXC/1.10.2611.19/License",
        url: "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.DXC/1.10.2611.19",
        sha256: "df55c8830e00dbda9b43331bc9fded0c48f9429f5ca1a5349d8b5aac4bb22a9d",
        feature: None,
        folder: "dxc",
        files: &[
            file("build/native/bin/x64/dxc.exe", "pkg/build/native/bin/x64/dxc.exe", "b72f208e5df4d40c7eb52a241942f49f88dccc377af6701b4b575f80a8b1cc0c", None),
            file("build/native/bin/x64/dxcompiler.dll", "pkg/build/native/bin/x64/dxcompiler.dll", "518cca724267f5d89e1ab5610b70cdcb29311ed65bb9f20ce956f451e7245238", None),
            file("build/native/bin/x64/dxil.dll", "pkg/build/native/bin/x64/dxil.dll", "5f85c590a2580c261c8969d1667b8ffeb9bd4bb4e983e067ec880ae4e7039b85", None),
            file("LICENSE-MS.txt", "pkg/LICENSE-MS.txt", "734f72f239fe7b07b4c7203f294c1a7ce27095687278bab7e56d630d7c672963", None),
            file("LICENSE-LLVM.txt", "pkg/LICENSE-LLVM.txt", "729615317e28dd03907e46f0fc3b5e88f7853cee61d1a1471d2749335516b46f", None),
            file("LICENCE-MIT.txt", "pkg/LICENCE-MIT.txt", "903df5512f7d02609fed0c780a9b704f5a3eeb6e4d84ebe42a29845c81899a3c", None),
        ],
    },
    // The FSR 4 upscaler.
    Library {
        name: "AMD FidelityFX SDK 2.4.0 (250 MB)",
        licence: "AMD FidelityFX SDK licence, https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/v2.4.0/Kits/FidelityFX/docs/license.md",
        url: "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/archive/refs/tags/v2.4.0.zip",
        sha256: "27120e3bbe0d0b30213825ad40f19077563f04f04572e252109a392d5fb522cb",
        feature: None,
        folder: "fidelityfx-sdk-2.4.0",
        files: &[
            file("FidelityFX-SDK-2.4.0/Kits/FidelityFX/signedbin/amd_fidelityfx_loader_dx12.dll", "Kits/FidelityFX/signedbin/amd_fidelityfx_loader_dx12.dll", "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb", Some("amd_fidelityfx_loader_dx12.dll")),
            file("FidelityFX-SDK-2.4.0/Kits/FidelityFX/signedbin/amd_fidelityfx_upscaler_dx12.dll", "Kits/FidelityFX/signedbin/amd_fidelityfx_upscaler_dx12.dll", "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace", Some("amd_fidelityfx_upscaler_dx12.dll")),
            file("FidelityFX-SDK-2.4.0/Kits/FidelityFX/docs/license.md", "Kits/FidelityFX/docs/license.md", "32357259b965d6a8001e9e508ba60eda6034027c5923a7d226ffbaff813c2bfb", Some("licenses/FidelityFX/license.md")),
        ],
    },
    // The device of an AMD card is created through it, where its driver has it.
    Library {
        name: "AMD GPU Services (AGS) 6.3.1",
        licence: "MIT licence, https://github.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/tree/v6.3.1",
        url: "https://github.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/archive/refs/tags/v6.3.1.zip",
        sha256: "46d5390997144516a919f63925c4584e2160305e81ee6fb3007149b7926daa75",
        feature: None,
        folder: "ags-sdk-6.3.1",
        files: &[
            file("AGS_SDK-6.3.1/ags_lib/lib/amd_ags_x64.dll", "amd_ags_x64.dll", "482b241ea855fdd59aaa7687c385ce4165b5340857e6a0e6d15ba27ecb65ee70", Some("amd_ags_x64.dll")),
            file("AGS_SDK-6.3.1/LICENSE*", "LICENSE.txt", "23a6e8fc35de67d8c703134a6539736317438a5d9f90ab9ca9d04236ebf6ac81", Some("licenses/AGS/LICENSE.txt")),
        ],
    },
    // DLSS, Ray Reconstruction, frame generation and Reflex, for NVIDIA cards. The same
    // files as scripts/package-files/GET-FILES.cmd gets for the ready-made packages.
    Library {
        name: "NVIDIA Streamline 2.14.16 with DLSS (263 MB)",
        licence: "MIT licence for Streamline, NVIDIA RTX SDKs licence for DLSS, https://github.com/NVIDIA-RTX/Streamline/tree/v2.14.16",
        url: "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip",
        sha256: "32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b",
        feature: None,
        folder: "streamline-2.14.16",
        files: &[
            file("bin/x64/nvngx_dlss.dll", "nvngx_dlss.dll", "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e", Some("streamline/nvngx_dlss.dll")),
            file("bin/x64/nvngx_dlssd.dll", "nvngx_dlssd.dll", "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee", Some("streamline/nvngx_dlssd.dll")),
            file("bin/x64/nvngx_dlssg.dll", "nvngx_dlssg.dll", "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7", Some("streamline/nvngx_dlssg.dll")),
            file("bin/x64/sl.common.dll", "sl.common.dll", "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75", Some("streamline/sl.common.dll")),
            file("bin/x64/sl.dlss.dll", "sl.dlss.dll", "18871eea87c90345da97d8109faa81ea7d5840e8d99b51b55b0e46cfa177f84e", Some("streamline/sl.dlss.dll")),
            file("bin/x64/sl.dlss_d.dll", "sl.dlss_d.dll", "8dff36fd063094eb1f659e8d4dcd52c7423859a9c4a3df3796084c48412d60ac", Some("streamline/sl.dlss_d.dll")),
            file("bin/x64/sl.dlss_g.dll", "sl.dlss_g.dll", "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f", Some("streamline/sl.dlss_g.dll")),
            file("bin/x64/sl.interposer.dll", "sl.interposer.dll", "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf", Some("streamline/sl.interposer.dll")),
            file("bin/x64/sl.pcl.dll", "sl.pcl.dll", "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770", Some("streamline/sl.pcl.dll")),
            file("bin/x64/sl.reflex.dll", "sl.reflex.dll", "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122", Some("streamline/sl.reflex.dll")),
            file("bin/x64/nvngx_dlss.license.txt", "nvngx_dlss.license.txt", "3027f23ca5a46dd9cb8183fbd522983a86f64d7daac5982912bf9f214671f294", Some("streamline/nvngx_dlss.license.txt")),
            file("bin/x64/reflex.license.txt", "reflex.license.txt", "ebf83c07fb3b2939908c3795d887afde3161c89a28ba391724efc784ce1bdabe", Some("streamline/reflex.license.txt")),
            file("bin/x64/nis.license.txt", "nis.license.txt", "f80ecfbce8a84a5b4c1c59dc5a9f0ee9cf5a989c9fba3a9486ee874f7595a454", Some("streamline/nis.license.txt")),
            file("license.txt", "license.txt", "7b6f23e7d6f3ad6292f9308d2b42cdc3d82ae4e9b2abb55f230279d83bedd43d", Some("streamline/license.txt")),
        ],
    },
];

/// The DLSS 5 file, from a release page of this project: it is too large for the
/// repository. Not one of [`LIBRARIES`]: a build without it is whole, and the folder
/// `dlss5` of the checkout goes before it.
pub const DLSS5: Library = Library {
    name: "the DLSS 5 file \"Cleaned CUDA NR\" (300 MB)",
    licence: "MIT licence, https://github.com/codyrainy1/Engine-Hook-Enhanced/blob/dlss5-test/dlss5/LICENSE.txt",
    url: "https://github.com/codyrainy1/Engine-Hook-Enhanced/releases/download/v3.3-dlss5-test-1/DLSS5-file.zip",
    sha256: "97db059bca818378e6eb294a22f2b0ee3a2ec12ffa212727c6e2c276ba1661f1",
    feature: None,
    folder: "dlss5-20270101",
    files: &[
        file("dlss/nvngx_dlssnr.dll", "nvngx_dlssnr.dll", "23775792ec30a9dc3dc1aeb8d3f44750870021a44eed48b0755e48556136af8b", Some("dlss/nvngx_dlssnr.dll")),
        file("licenses/DLSS5/LICENSE.txt", "LICENSE.txt", "5403e7d17865d16c51cc20fbe2bca50151589cf97ca1150b9b218edfbfbfc065", Some("licenses/DLSS5/LICENSE.txt")),
    ],
};

/// Makes `library` whole in `vendor`: nothing to do when every file is there
/// with the right hash, else a download. `Ok(true)`: it was downloaded.
pub fn provide(library: &Library, vendor: &Path) -> Result<bool, String> {
    let right = |file: &File| {
        let path = vendor.join(library.folder).join(file.path);
        Ok::<_, String>(path.is_file() && sha256(&path)? == file.sha256)
    };
    if all(library.files, right)? {
        return Ok(false);
    }
    // One cargo at a time: checkouts can share a vendor folder.
    let work = vendor.join("download").join(library.folder);
    fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let lock = fs::File::create(vendor.join("download/lock")).map_err(|e| format!("{}: {e}", vendor.display()))?;
    lock.lock().map_err(|e| format!("{}: {e}", vendor.display()))?;
    if all(library.files, right)? {
        return Ok(false); // another cargo did it meanwhile
    }

    println!("cargo::warning=downloading {} into vendor/. Its licence: {}", library.name, library.licence);
    download(library, &work)?;
    unpack(library, &work)?;
    for file in library.files {
        let from = unpacked(&work, file.member)?;
        if sha256(&from)? != file.sha256 {
            return Err(format!("{}: {} is not the file expected in the archive: please report this", library.name, file.member));
        }
        place(&from, &vendor.join(library.folder).join(file.path))?;
    }
    fs::remove_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    Ok(true)
}

fn all(files: &[File], right: impl Fn(&File) -> Result<bool, String>) -> Result<bool, String> {
    for file in files {
        if !right(file)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Fetches the archive to `<work>/archive.zip`. An interrupted download goes
/// on from where it stopped; a wrong hash deletes it.
fn download(library: &Library, work: &Path) -> Result<(), String> {
    let archive = work.join("archive.zip");
    if archive.is_file() && sha256(&archive)? == library.sha256 {
        return Ok(());
    }
    let begun = archive.is_file();
    let curl = || {
        tool("curl")
            .current_dir(work)
            .args(["--fail", "--location", "--proto-redir", "=https", "--silent", "--show-error"])
            .args(["--connect-timeout", "30", "--speed-limit", "1000", "--speed-time", "60"])
            .args(["--continue-at", "-", "--output", "archive.zip", library.url])
            .output()
            .map_err(|e| format!("cannot run `curl`, which the build downloads with: {e}. Install it and build again"))
    };
    let mut output = curl()?;
    // The server cannot go on from the middle (22, 33, 36): from the start.
    if begun && matches!(output.status.code(), Some(22 | 33 | 36)) {
        fs::remove_file(&archive).map_err(|e| format!("{}: {e}", archive.display()))?;
        output = curl()?;
    }
    if !output.status.success() {
        return Err(format!(
            "{}: the download stopped. Check the connection and build again: it goes on from there. {}",
            library.name,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    if sha256(&archive)? != library.sha256 {
        let _ = fs::remove_file(&archive);
        return Err(format!(
            "{}: the file from {} does not have the expected SHA-256 {}. It was deleted and nothing of it is used. \
             Build again; if this repeats, please report it",
            library.name, library.url, library.sha256
        ));
    }
    Ok(())
}

fn unpack(library: &Library, work: &Path) -> Result<(), String> {
    let mut unzip = if cfg!(windows) { tool("tar") } else { tool("unzip") };
    unzip.current_dir(work).args(if cfg!(windows) { ["-xf", "archive.zip"] } else { ["-qo", "archive.zip"] });
    run(unzip.args(library.files.iter().map(|file| file.member))).map(drop)
}

/// Where `member` was unpacked to.
fn unpacked(work: &Path, member: &str) -> Result<PathBuf, String> {
    let path = work.join(member);
    let Some((folder, start)) = member.strip_suffix('*').and_then(|start| start.rsplit_once('/')) else { return Ok(path) };
    let mut entries = work.join(folder).read_dir().map_err(|e| format!("{member}: {e}"))?.flatten();
    entries.find(|entry| entry.file_name().to_string_lossy().starts_with(start)).map(|entry| entry.path()).ok_or(format!("{member}: not in the archive"))
}

/// Moves `from` to `to`, whole or not at all. The date is an old one: cargo
/// runs a build script again when a file is newer than its last run.
fn place(from: &Path, to: &Path) -> Result<(), String> {
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    fs::create_dir_all(to.parent().expect("a folder"))
        .and_then(|()| fs::File::options().write(true).open(from)?.set_modified(old))
        .and_then(|()| fs::rename(from, to))
        .map_err(|e| format!("{}: {e}", to.display()))
}

pub fn sha256(path: &Path) -> Result<String, String> {
    let mut hash = if cfg!(windows) { tool("certutil") } else { tool("sha256sum") };
    if cfg!(windows) {
        hash.arg("-hashfile").arg(path).arg("SHA256");
    } else {
        hash.arg(path);
    }
    let said = run(&mut hash)?;
    // The tools' other words depend on the system's language.
    let hash = said.split_whitespace().find(|word| word.len() == 64 && word.bytes().all(|b| b.is_ascii_hexdigit()));
    hash.map(str::to_lowercase).ok_or_else(|| format!("{}: no SHA-256 in: {said}", path.display()))
}

/// A tool of the system. On Windows the one in System32: Git Bash puts
/// another `tar` first, which cannot read a zip archive.
pub fn tool(name: &str) -> Command {
    match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => Command::new(Path::new(&root).join("System32").join(name).with_extension("exe")),
        _ => Command::new(name),
    }
}

/// Runs `command` and returns what it printed.
fn run(command: &mut Command) -> Result<String, String> {
    let name = Path::new(command.get_program()).display().to_string();
    let output = command.output().map_err(|e| format!("cannot run `{name}`, which the build needs: {e}. Install it and build again"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if !output.status.success() {
        return Err(format!("`{name}`: {} {}", output.status, text(&output.stderr)));
    }
    Ok(text(&output.stdout))
}
