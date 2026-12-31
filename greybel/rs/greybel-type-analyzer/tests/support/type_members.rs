use super::overrides::OverrideProject;

pub const LINE: &str = "type Line
  |front: number
end type
show = function(line: Line)
  print line.|front
end function";

const NAME: &str = "front";

/// 1-based line numbers of references and renames per `front` mark.
pub struct MemberQuery(OverrideProject, usize);

impl MemberQuery {
    pub fn load(source: &str) -> Self {
        Self(
            OverrideProject::load(source),
            source.matches(&format!("|{NAME}")).count(),
        )
    }

    pub fn references(&self) -> Vec<Vec<u32>> {
        (0..self.1)
            .map(|mark| Self::lines(self.0.references(mark)))
            .collect()
    }

    pub fn rename(&self) -> Vec<Vec<u32>> {
        (0..self.1)
            .map(|mark| Self::lines(self.0.rename(mark, "side")))
            .collect()
    }

    fn lines(positions: Vec<(u32, u32)>) -> Vec<u32> {
        positions.into_iter().map(|(line, _)| line).collect()
    }
}
