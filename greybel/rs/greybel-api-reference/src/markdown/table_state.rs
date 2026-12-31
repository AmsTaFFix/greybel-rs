use crate::protocol::{TableCell, TableRow};

#[derive(Default)]
pub(super) struct TableState {
    pub(super) head: Vec<TableCell>,
    pub(super) rows: Vec<TableRow>,
    pub(super) cells: Vec<TableCell>,
}
