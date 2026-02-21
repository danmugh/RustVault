use redis::AsyncCommands;

pub async fn check(
    conn: &mut redis::aio::MultiplexedConnection,
    key_id: &str,
    limit: i64,
) -> anyhow::Result<bool> {
    let rk = format!("rl:{key_id}");
    let count: i64 = conn.incr(&rk, 1i64).await?;
    if count == 1 {
        conn.expire::<_, ()>(&rk, 60).await?;
    }
    Ok(count <= limit)
}
