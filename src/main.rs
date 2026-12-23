#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod api;
mod covers;
mod etiquetas;
mod foto;
mod hora;
mod login;
mod mezcla;
mod player;
mod store;
mod sys;
mod ultimo;

#[cfg(windows)]
mod ambiente;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod bloques;
#[cfg(windows)]
mod escenario;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod juego;
#[cfg(windows)]
mod medidor;
#[cfg(windows)]
mod menu;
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
    if sys::first_instance()
        && let Err(e) = window::run(std::env::args().any(|a| a == sys::HIDDEN))
    {
        window::complain(&format!("Fluify no pudo abrirse en esta PC.\n\n{e}"));
    }
}

#[cfg(not(windows))]
fn main() {
    println!("Fluify es para Windows.");
}
