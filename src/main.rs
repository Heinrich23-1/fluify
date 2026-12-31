#![cfg_attr(not(test), windows_subsystem = "windows")]

mod actualizar;
mod ajustes;
mod ambiente;
mod api;
mod app;
mod archivos;
mod arrastre;
mod ayudas;
mod biografia;
mod bitacora;
mod bloques;
mod busca;
mod cambios;
mod columnas;
mod covers;
mod diario;
mod dispositivos;
mod ecualizador;
mod escenario;
mod explorar;
mod fiestas;
mod fila;
mod foto;
mod fundido;
mod gemelas;
mod hora;
mod idioma;
mod inicio;
mod juego;
mod letras;
mod login;
mod medidor;
mod menu;
mod mezcla;
mod mini;
mod musica;
mod navidad;
mod novedades;
mod orden;
mod player;
mod propias;
mod repetidas;
mod reserva;
mod store;
mod sys;
mod tocador;
mod trazo;
mod ui;
mod ultimo;
mod view;
mod vuelta;

#[cfg(not(windows))]
#[path = "linux/atajos.rs"]
mod atajos;
#[cfg(not(windows))]
#[path = "linux/partida.rs"]
mod partida;

// Lo que cambia con cada sistema: en Windows está acá mismo, y en Linux, en `linux/`.
#[cfg_attr(not(windows), path = "linux/caida.rs")]
mod caida;
#[cfg_attr(not(windows), path = "linux/desvio.rs")]
mod desvio;
#[cfg_attr(not(windows), path = "linux/gpu.rs")]
mod gpu;
#[cfg_attr(not(windows), path = "linux/instalador.rs")]
mod instalador;
#[cfg_attr(not(windows), path = "linux/oido.rs")]
mod oido;
#[cfg_attr(not(windows), path = "linux/panel.rs")]
mod panel;
#[cfg_attr(not(windows), path = "linux/salida.rs")]
mod salida;
#[cfg_attr(not(windows), path = "linux/text.rs")]
mod text;
#[cfg_attr(not(windows), path = "linux/window.rs")]
mod window;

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
