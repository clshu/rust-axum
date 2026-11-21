#![allow(unused)]

use anyhow::Result;
use serde_json::json;

const URL: &str = "http://localhost:8080";

#[tokio::test]
async fn ticket_dev() -> Result<()> {
    let hc = httpc_test::new_client(URL)?;

    let req_ticket = hc.do_post(
        "/api/tickets",
        json!({
           "title": "Ticket AAA"
        }),
    );

    req_ticket.await?.print().await?;

    let req_ticket = hc.do_post(
        "/api/tickets",
        json!({
           "title": "Ticket BBB"
        }),
    );

    req_ticket.await?.print().await?;

    let req_ticket = hc.do_post(
        "/api/tickets",
        json!({
           "title": "Ticket CCC"
        }),
    );

    req_ticket.await?.print().await?;

    // -- List all tickets and keep the result.
    let res = hc.do_get("/api/tickets").await?;
    res.print().await?;
    let tickets = res.json_body()?;
    let tickets = tickets
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("GET /api/tickets did not return a JSON array"))?;
    assert!(!tickets.is_empty(), "expected at least one ticket");

    let ids: Vec<String> = tickets
        .iter()
        .map(|t| {
            t["id"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow::anyhow!("ticket without string id: {t}"))
        })
        .collect::<Result<_>>()?;

    // -- Get the first ticket by id.
    let first_id = &ids[0];
    let res = hc.do_get(&format!("/api/tickets/{first_id}")).await?;
    res.print().await?;
    assert!(res.status().is_success(), "get by id should succeed");
    assert_eq!(res.json_value::<String>("/id")?, *first_id);

    // -- Delete every ticket.
    for id in &ids {
        let res = hc.do_delete(&format!("/api/tickets/{id}")).await?;
        res.print().await?;
        assert!(res.status().is_success(), "delete {id} should succeed");
    }

    // -- The first ticket is gone: get by id and delete must both fail.
    let res = hc.do_get(&format!("/api/tickets/{first_id}")).await?;
    res.print().await?;
    assert!(
        !res.status().is_success(),
        "get by id after delete should fail"
    );

    let res = hc.do_delete(&format!("/api/tickets/{first_id}")).await?;
    res.print().await?;
    assert!(
        !res.status().is_success(),
        "delete after delete should fail"
    );

    // -- List all tickets again: should be an empty array.
    let res = hc.do_get("/api/tickets").await?;
    res.print().await?;
    assert!(res.status().is_success(), "list should succeed");
    let tickets = res.json_body()?;
    let tickets = tickets
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("GET /api/tickets did not return a JSON array"))?;
    assert!(
        tickets.is_empty(),
        "expected no tickets after deleting all, got {tickets:?}"
    );

    Ok(())
}
