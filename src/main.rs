#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod actualizar;
mod api;
mod archivos;
mod busca;
mod covers;
mod foto;
mod hora;
mod idioma;
#[cfg(windows)]
mod letras;
mod login;
mod mezcla;
mod musica;
mod novedades;
#[cfg(windows)]
mod panel;
mod player;
mod store;
mod sys;
mod ultimo;

#[cfg(windows)]
mod ambiente;
#[cfg(windows)]
mod ayudas;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod arrastre;
#[cfg(windows)]
mod biografia;
#[cfg(windows)]
mod bloques;
#[cfg(windows)]
mod cambios;
#[cfg(windows)]
mod dispositivos;
#[cfg(windows)]
mod escenario;
#[cfg(windows)]
mod fila;
#[cfg(windows)]
mod orden;
#[cfg(windows)]
mod repetidas;
mod reserva;
mod fundido;
#[cfg(windows)]
mod propias;
#[cfg(windows)]
mod tocador;
#[cfg(windows)]
mod gemelas;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod inicio;
#[cfg(windows)]
mod caida;
#[cfg(windows)]
mod instalador;
#[cfg(windows)]
mod juego;
#[cfg(windows)]
mod medidor;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod fiestas;
#[cfg(windows)]
mod mini;
#[cfg(windows)]
mod text;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod view;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    caida::watch();
    idioma::set(&store::Account::load().language);
    if let Some(task) = instalador::wanted() {
        if let Err(e) = instalador::run(task) {
            window::complain(&format!("{}\n\n{e}", idioma::tr("El instalador de Fluify no pudo abrirse en esta PC.")));
        }
        return;
    }
    if sys::first_instance()
        && let Err(e) = window::run(std::env::args().any(|a| a == sys::HIDDEN))
    {
        window::complain(&format!("{}\n\n{e}", idioma::tr("Fluify no pudo abrirse en esta PC.")));
    }
}

#[cfg(not(windows))]
fn main() {
    println!("Fluify es para Windows.");
}
