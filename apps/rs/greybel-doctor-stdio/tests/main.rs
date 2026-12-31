mod protocol;
mod support;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    use greybel_doctor::schema as doctor;
    use ::greyhack_setup::schema as greyhack_setup;

    pub mod doctor_client;
}
