use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, setup_player};
use crate::support::parity::compare_with_wait_clock;
use crate::support::parity_npc_mail::{
    COOLDOWN, find_dismissal_npc, find_mail_npcs, format_accounts, format_addresses,
    join_mail_network,
};

#[tokio::test]
async fn should_match_intrinsics_for_the_mails_of_npc_accounts() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let first_snapshot = join_mail_network(&client).await;

    client.setup_mail("parity", "mailpass1").await.unwrap();

    let fired_user = find_dismissal_npc(&first_snapshot)
        .expect("an NPC to dismiss")
        .user
        .clone();

    client
        .fire_npc(&first_snapshot.public_ip, &fired_user)
        .await
        .unwrap();
    // Dismissal does not update the workstation's cached NPC state, so refresh it before testing mail login.
    client
        .refresh_npc_account(&first_snapshot.public_ip, &fired_user)
        .await
        .unwrap();

    let snapshot = client.network_state().await.unwrap();
    let npcs = find_mail_npcs(&snapshot);
    let player = snapshot.player_mail.as_ref().unwrap();
    // Randomly generated mail is compared only by kind and sender.
    let script = format!(
        r#"accounts = [{accounts}]
known = [{known}]
subjects = ["coffee during the break?", "I have a break later", "I will be in the break room", "Don't miss this opportunity!", "a discount for you!", "You can't miss these offers!", "About the company", "about the admin", "something suspicious", "RE: stuff"]
isKnown = function(list, address)
  for candidate in list
    if candidate == address then return true
  end for
  return false
end function
print mail_login(known[0], "wrong")
lazy = accounts[accounts.len - 1]
boxes = []
used = []
for account in accounts[:accounts.len - 1]
  box = mail_login(account[0], account[1])
  print typeof(box)
  if typeof(box) == "MetaMail" then
    boxes.push(box)
    used.push(account)
  else
    print box
  end if
end for
counts = []
threadBox = null
threadId = ""
for index in boxes.indexes
  {cooldown}
  summaries = boxes[index].fetch
  spam = 0
  bad = 0
  odd = []
  for summary in summaries
    from = ""
    subject = ""
    id = ""
    for line in summary.split(char(10))
      if id == "" and line.len >= 8 and line[:8] == "MailID: " then id = line[8:]
      if from == "" and line.len >= 6 and line[:6] == "From: " then from = line[6:]
      if subject == "" and line.len >= 9 and line[:9] == "Subject: " then subject = line[9:]
    end for
    ok = subject[:6] == "about "
    for candidate in subjects
      if candidate == subject then ok = true
    end for
    if not ok then
      bad = bad + 1
      odd.push(subject + " / " + from)
    end if
    if from.len >= 9 and from[:9] == "no-reply@" then
      spam = spam + 1
    else if not isKnown(known, from) and subject != "RE: stuff" then
      bad = bad + 1
      odd.push(subject + " / " + from)
    end if
    if subject == "RE: stuff" and threadBox == null then
      threadBox = boxes[index]
      threadId = id
    end if
  end for
  print "spam within three: " + (spam <= 3)
  print "unexpected mails: " + bad
  if odd.len > 0 then print odd
  counts.push(summaries.len)
end for
for index in used.indexes[:3]
  again = mail_login(used[index][0], used[index][1])
  {cooldown}
  print "second login adds nothing: " + (again.fetch.len == counts[index])
end for
if threadId != "" then
  {cooldown}
  parts = threadBox.read([threadId])[0].split(char(10) + char(10))
  print "conversation has several messages: " + (parts.len >= 3)
end if
player = mail_login("{player}", "{player_password}")
{cooldown}
print player.send(lazy[0], "Hello", "From the player")
{cooldown}
lazyBox = mail_login(lazy[0], lazy[1])
print typeof(lazyBox)
{cooldown}
mails = lazyBox.fetch
print "delivered mail comes last: " + (mails[0].indexOf("Subject: Hello") != null)
print mails.len >= 1"#,
        accounts = format_accounts(&npcs),
        known = format_addresses(&npcs),
        cooldown = COOLDOWN,
        player = player.address,
        player_password = player.password,
    );

    compare_with_wait_clock(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_the_zero_day_mails_of_npc_accounts() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let first_snapshot = join_mail_network(&client).await;

    client
        .configure_zero_day_info(&first_snapshot.public_ip)
        .await
        .unwrap();

    let snapshot = client.network_state().await.unwrap();
    let npcs = find_mail_npcs(&snapshot);

    assert!(npcs.iter().any(|npc| npc.company_align != 0));

    let script = format!(
        r#"accounts = [{accounts}]
boxes = []
for account in accounts
  box = mail_login(account[0], account[1])
  print typeof(box)
  boxes.push(box)
end for
for box in boxes
  if typeof(box) == "MetaMail" then
    {cooldown}
    count = 0
    for summary in box.fetch
      if summary.indexOf("Subject: About the company") != null then count = count + 1
    end for
    print "zero-day mails: " + count
  end if
end for"#,
        accounts = format_accounts(&npcs),
        cooldown = COOLDOWN,
    );

    compare_with_wait_clock(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}
