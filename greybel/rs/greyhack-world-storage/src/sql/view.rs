use std::collections::HashMap;

use turso::{Row, Statement};

use super::{Code, FromSql};

pub(crate) struct ColumnIndex(HashMap<String, usize>);

impl ColumnIndex {
    pub(crate) fn from_statement(statement: &Statement) -> Self {
        Self(
            statement
                .columns()
                .iter()
                .enumerate()
                .map(|(index, column)| (column.name().to_owned(), index))
                .collect(),
        )
    }
}

pub struct RowView<'a> {
    pub(crate) row: &'a Row,
    pub(crate) columns: &'a ColumnIndex,
}

impl RowView<'_> {
    pub fn get<T: FromSql>(&self, name: &str) -> turso::Result<T> {
        let index = *self
            .columns
            .0
            .get(name)
            .unwrap_or_else(|| panic!("column `{name}` is not in the query"));

        T::from_sql(self.row.get_value(index)?)
    }

    pub fn get_code<T>(&self, name: &str) -> turso::Result<T>
    where
        T: TryFrom<i64>,
        T::Error: std::fmt::Display,
    {
        self.get::<Code<T>>(name).map(|Code(value)| value)
    }

    pub fn get_code_opt<T>(&self, name: &str) -> turso::Result<Option<T>>
    where
        T: TryFrom<i64>,
        T::Error: std::fmt::Display,
    {
        Ok(self.get::<Option<Code<T>>>(name)?.map(|Code(value)| value))
    }

    pub fn first<T: FromSql>(&self) -> turso::Result<T> {
        self.nth(0)
    }

    pub fn nth<T: FromSql>(&self, index: usize) -> turso::Result<T> {
        T::from_sql(self.row.get_value(index)?)
    }
}

pub trait FromRow: Sized {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self>;
}

pub struct Scalar<T>(pub T);

impl<T: FromSql> FromRow for Scalar<T> {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok(Self(row.first()?))
    }
}

impl<A: FromSql, B: FromSql> FromRow for (A, B) {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok((row.nth(0)?, row.nth(1)?))
    }
}

impl<A: FromSql, B: FromSql, C: FromSql> FromRow for (A, B, C) {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok((row.nth(0)?, row.nth(1)?, row.nth(2)?))
    }
}
