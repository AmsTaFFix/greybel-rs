use greybel_transpiler::emit::*;

pub fn create_filled_output() -> EmitOutput {
    let mut output = EmitOutput::default();

    output.push("a");
    output.push_eol();
    output.push("b\nc");
    output.push_eol();
    output.push("unfinished");
    output.append_comment(0, "x");
    output.append_comment(0, "y");

    output
}
