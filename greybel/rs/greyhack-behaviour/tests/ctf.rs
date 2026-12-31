use greyhack_behaviour::{calculate_creator_reward, calculate_player_reward};

#[test]
fn should_round_player_rewards_from_the_unrounded_float_expression() {
    assert_eq!(calculate_player_reward(1, 4, 10), 47);
}

#[test]
fn should_round_creator_rewards_from_the_unrounded_float_expression() {
    assert_eq!(calculate_creator_reward(0.01, 36, 1), 3);
}
