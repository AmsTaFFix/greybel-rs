/// Two ops as `JsonConvert.SerializeObject(List<GuiOp>)` writes them: every field, nulls, enums as numbers.
pub const GAME_JSON: &str = concat!(
    r#"[{"op":0,"window":3,"id":null,"widget":0,"parent":null,"text":"Login","value":null,"items":null,"#,
    r#""width":400,"height":300,"rows":0,"enabled":null,"visible":null,"color":null,"program":"login"},"#,
    r#"{"op":1,"window":3,"id":"mode","widget":5,"parent":"opts","text":null,"value":"1","items":["a","b"],"#,
    r#""width":0,"height":0,"rows":0,"enabled":false,"visible":null,"color":null,"program":null}]"#
);
