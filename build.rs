// Compila o shader durante a build, assim o app não precisa carregar o d3dcompiler (economiza RAM).
use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/vidro.hlsl");
    let raiz = PathBuf::from(env::var("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let fxc = std::fs::read_dir(&raiz).expect("Windows SDK não encontrado")
        .filter_map(|d| Some(d.ok()?.path().join("x64/fxc.exe"))).filter(|p| p.exists()).max().expect("fxc.exe não encontrado");
    let saida = PathBuf::from(env::var("OUT_DIR").unwrap());
    // ícone, versão e manifesto dentro do executável
    println!("cargo:rerun-if-changed=recursos");
    let res = saida.join("gota.res"); let rc = saida.join("gota.rc");
    // a versão vem do Cargo.toml, para haver um lugar só para mudar
    let v = env::var("CARGO_PKG_VERSION").unwrap(); let t = std::fs::read_to_string("recursos/gota.rc").unwrap();
    std::fs::write(&rc, t.replace("0,0,0,0", &format!("{},0", v.replace('.', ","))).replace("0.0.0", &v)).unwrap();
    let o = Command::new(fxc.with_file_name("rc.exe")).args(["/nologo", "/i", "recursos", "/fo"]).arg(&res).arg(&rc).output().unwrap();
    if !o.status.success() { panic!("{}", String::from_utf8_lossy(&o.stdout)); }
    println!("cargo:rustc-link-arg-bins={}", res.display());
    for (f, perfil) in [("vs", "vs_5_0"), ("desce", "ps_5_0"), ("sobe", "ps_5_0"), ("ps", "ps_5_0")] {
        let o = Command::new(&fxc).args(["/nologo", "/O3", "/Qstrip_reflect", "/Qstrip_debug", "/T", perfil, "/E", f, "/Fo"])
            .arg(saida.join(format!("{f}.cso"))).arg("src/vidro.hlsl").output().unwrap();
        if !o.status.success() { panic!("{}", String::from_utf8_lossy(&o.stderr)); }
    }
}
