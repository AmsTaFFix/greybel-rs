use greybel_transpiler::names::*;

pub fn create_alias(table: &mut NameTable, original_name: &str) -> String {
    table
        .create(original_name)
        .unwrap_or(original_name)
        .to_owned()
}

pub fn create_table(charset: &[char], forbidden: &[&str], original_names: &[&str]) -> NameTable {
    let mut table = NameTable::new(charset.to_vec()).forbid(forbidden.iter().copied());

    for original_name in original_names {
        table.create(original_name);
    }

    table
}
