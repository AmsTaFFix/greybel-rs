use crate::support::parity_game_over::strike;

#[tokio::test]
async fn should_match_the_game_when_the_third_strike_ends_the_game() {
    strike(3).await;
}

#[tokio::test]
async fn should_match_the_game_when_the_first_strike_is_given() {
    strike(1).await;
}
