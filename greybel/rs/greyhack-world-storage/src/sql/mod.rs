mod value;
mod view;

use turso::{Connection, IntoParams};
pub use value::{Code, FromSql};
use view::ColumnIndex;
pub use view::{FromRow, RowView, Scalar};

pub async fn execute(conn: &Connection, sql: &str, params: impl IntoParams) -> turso::Result<u64> {
    conn.prepare_cached(sql).await?.execute(params).await
}

pub async fn insert(conn: &Connection, sql: &str, params: impl IntoParams) -> turso::Result<i64> {
    execute(conn, sql, params).await?;

    Ok(conn.last_insert_rowid())
}

pub async fn fetch_all<T: FromRow>(
    conn: &Connection,
    sql: &str,
    params: impl IntoParams,
) -> turso::Result<Vec<T>> {
    let mut statement = conn.prepare_cached(sql).await?;
    let columns = ColumnIndex::from_statement(&statement);
    let mut rows = statement.query(params).await?;
    let mut values = Vec::new();

    while let Some(row) = rows.next().await? {
        values.push(T::from_row(&RowView {
            row: &row,
            columns: &columns,
        })?);
    }

    Ok(values)
}

pub async fn fetch_opt<T: FromRow>(
    conn: &Connection,
    sql: &str,
    params: impl IntoParams,
) -> turso::Result<Option<T>> {
    let mut statement = conn.prepare_cached(sql).await?;
    let columns = ColumnIndex::from_statement(&statement);
    let mut rows = statement.query(params).await?;

    match rows.next().await? {
        Some(row) => Ok(Some(T::from_row(&RowView {
            row: &row,
            columns: &columns,
        })?)),
        None => Ok(None),
    }
}

pub async fn fetch_column<T: FromSql>(
    conn: &Connection,
    sql: &str,
    params: impl IntoParams,
) -> turso::Result<Vec<T>> {
    let rows = fetch_all::<Scalar<T>>(conn, sql, params).await?;

    Ok(rows.into_iter().map(|Scalar(value)| value).collect())
}

pub async fn fetch_value<T: FromSql>(
    conn: &Connection,
    sql: &str,
    params: impl IntoParams,
) -> turso::Result<Option<T>> {
    let row = fetch_opt::<Scalar<T>>(conn, sql, params).await?;

    Ok(row.map(|Scalar(value)| value))
}
