//! Compila `dibujo.hlsl` con el compilador de Microsoft. Correr desde esta carpeta.
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::core::PCSTR;

fn bytes(b: &ID3DBlob) -> &[u8] {
    // SAFETY: el puntero y el tamaño valen mientras viva el objeto.
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer().cast(), b.GetBufferSize()) }
}

fn main() {
    let source = std::fs::read("dibujo.hlsl").unwrap();
    let mut bad = false;
    for name in ["vs", "ps", "vs_flat", "ps_down", "ps_up"] {
        let entry = format!("{name}\0");
        let target = format!("{}_4_0\0", &name[..2]);
        let (mut code, mut errors) = (None, None);
        // SAFETY: las cadenas terminan en cero y viven toda la llamada.
        let done = unsafe {
            D3DCompile(source.as_ptr().cast(), source.len(), None, None, None, PCSTR(entry.as_ptr()), PCSTR(target.as_ptr()), D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors))
        };
        if let Some(e) = &errors {
            println!("{name}: {}", String::from_utf8_lossy(bytes(e)));
        }
        match (done, code) {
            (Ok(()), Some(code)) => {
                println!("{name}: {} bytes", bytes(&code).len());
                std::fs::write(format!("../src/sombras/{name}.cso"), bytes(&code)).unwrap();
            }
            _ => bad = true,
        }
    }
    std::process::exit(i32::from(bad));
}
