use greybel_interpreter::{Native, NativeDefault};

pub fn find_default_port(methods: &[(&str, &Native)], name: &str) -> NativeDefault {
    let native = methods
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, native)| native)
        .expect("method");

    native
        .params()
        .iter()
        .find(|param| param.name() == "port")
        .expect("port parameter")
        .default()
}
