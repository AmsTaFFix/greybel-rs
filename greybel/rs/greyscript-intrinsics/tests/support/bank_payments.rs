pub const SCRIPT: &str = r#"
admin = __get_internal_greybel()
network = admin.network(get_router.public_ip)
print network.hire_admin
print network.fire_admin
print network.fire_admin
print network.hire_admin
"#;
