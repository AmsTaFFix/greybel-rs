use greyhack_behaviour::Side;
use greyhack_world_economy::Trade;

use crate::support::economy_market::{balance, bank_balance, create_market_world, offers};

#[tokio::test]
async fn should_wait_for_buyers_when_selling_into_an_empty_market() {
    let (world, seller, _) = create_market_world().await;

    let trade_result = world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 40.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    assert_eq!(trade_result, Some(Ok(Trade::Open)));
}

#[tokio::test]
async fn should_trade_what_is_offered_and_wait_for_the_rest_of_a_larger_buy() {
    let (world, seller, buyer) = create_market_world().await;
    let _ = world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 40.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    let trade_result = world
        .modules
        .economy
        .market
        .buy_coin("Bitcoin", 60.0, 10.0, buyer, "buyer-sub")
        .await
        .unwrap();

    assert_eq!(trade_result, Some(Ok(Trade::Partial)));
    assert_eq!(balance(&world, buyer, "Bitcoin").await, Some(40.0));
    assert_eq!(balance(&world, seller, "Bitcoin").await, Some(0.0));
    assert_eq!(bank_balance(&world, "seller-bank").await, 400.0);
    assert!(offers(&world, "Bitcoin", Side::Sell).await.is_empty());

    let buy_offers = offers(&world, "Bitcoin", Side::Buy).await;

    assert_eq!(buy_offers.len(), 1);
    assert_eq!(buy_offers[0].amount, 20.0);
}

#[tokio::test]
async fn should_wait_for_sellers_when_buying_from_an_empty_market() {
    let (world, _, buyer) = create_market_world().await;

    let trade_result = world
        .modules
        .economy
        .market
        .buy_coin("Bitcoin", 40.0, 10.0, buyer, "buyer-sub")
        .await
        .unwrap();

    assert_eq!(trade_result, Some(Ok(Trade::Open)));
}

#[tokio::test]
async fn should_complete_a_waiting_buy_with_a_sell() {
    let (world, seller, buyer) = create_market_world().await;
    let _ = world
        .modules
        .economy
        .market
        .buy_coin("Bitcoin", 40.0, 10.0, buyer, "buyer-sub")
        .await
        .unwrap();

    let trade_result = world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 40.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    assert_eq!(trade_result, Some(Ok(Trade::Complete)));
    assert_eq!(balance(&world, buyer, "Bitcoin").await, Some(40.0));
    assert_eq!(bank_balance(&world, "buyer-bank").await, 99_600.0);
    assert!(offers(&world, "Bitcoin", Side::Buy).await.is_empty());
    assert!(offers(&world, "Bitcoin", Side::Sell).await.is_empty());
}

#[tokio::test]
async fn should_skip_a_buy_offer_its_buyer_can_no_longer_pay() {
    let (world, seller, buyer) = create_market_world().await;
    let _ = world
        .modules
        .economy
        .market
        .buy_coin("Bitcoin", 40.0, 10.0, buyer, "buyer-sub")
        .await
        .unwrap();

    world
        .modules
        .economy
        .bank
        .deposit("buyer-bank", -100_000.0)
        .await
        .unwrap();

    let trade_result = world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 40.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    assert_eq!(trade_result, Some(Ok(Trade::Open)));
    assert_eq!(bank_balance(&world, "buyer-bank").await, 0.0);
    assert_eq!(balance(&world, seller, "Bitcoin").await, Some(40.0));
}

#[tokio::test]
async fn should_feed_a_matched_trade_into_the_daily_price_update() {
    let (world, seller, buyer) = create_market_world().await;
    let coin = world
        .modules
        .economy
        .coins
        .coin_by_name("Bitcoin")
        .await
        .unwrap()
        .unwrap();
    let _ = world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 40.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    world
        .modules
        .economy
        .market
        .buy_coin("Bitcoin", 40.0, 10.0, buyer, "buyer-sub")
        .await
        .unwrap();
    world.modules.economy.market.update_prices().await.unwrap();

    assert_eq!(
        world
            .modules
            .economy
            .coins
            .coin_by_name("Bitcoin")
            .await
            .unwrap()
            .unwrap()
            .price,
        10.0
    );
    assert_eq!(
        world
            .modules
            .economy
            .market
            .price_history(coin.id)
            .await
            .unwrap()
            .last()
            .unwrap()
            .price,
        10.0
    );
}

#[tokio::test]
async fn should_give_nothing_for_a_wallet_that_is_missing() {
    let (world, _, _) = create_market_world().await;

    let trade_result = world
        .modules
        .economy
        .market
        .buy_coin(
            "Bitcoin",
            1.0,
            1.0,
            greyhack_world_economy::WalletId::new(99),
            "buyer-sub",
        )
        .await
        .unwrap();

    assert_eq!(trade_result, None);
}

#[tokio::test]
async fn should_move_the_coins_of_a_waiting_offer_through_its_sub_wallet() {
    let (world, seller, buyer) = create_market_world().await;
    let coin = world
        .modules
        .economy
        .coins
        .coin_id("Bitcoin")
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .economy
        .market
        .buy_coin("Bitcoin", 10.0, 10.0, buyer, "buyer-sub")
        .await
        .unwrap();

    world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 10.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    let fetch_subwallet_balance = |user: &'static str| {
        let world = &world;

        async move {
            world
                .modules
                .economy
                .wallets
                .subwallet(coin, user)
                .await
                .unwrap()
                .unwrap()
                .balance
        }
    };

    assert_eq!(fetch_subwallet_balance("buyer-sub").await, 10.0);
    assert_eq!(fetch_subwallet_balance("seller-sub").await, 30.0);
}

#[tokio::test]
async fn should_keep_coins_a_pending_sale_offers_from_a_transfer() {
    let (world, seller, _) = create_market_world().await;
    let coin = world
        .modules
        .economy
        .coins
        .coin_id("Bitcoin")
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .economy
        .market
        .sell_coin("Bitcoin", 30.0, 10.0, seller, "seller-sub")
        .await
        .unwrap();

    let oversized_transfer = world
        .modules
        .economy
        .wallets
        .transfer(coin, "seller-sub", "buyer-sub", 20, "01/Jan/2000 - 00:00")
        .await
        .unwrap();
    let remaining_transfer = world
        .modules
        .economy
        .wallets
        .transfer(coin, "seller-sub", "buyer-sub", 10, "01/Jan/2000 - 00:00")
        .await
        .unwrap();

    assert_eq!(
        oversized_transfer,
        Err(greyhack_world_economy::TransferFailure::SaleOfferShortfall)
    );
    assert_eq!(remaining_transfer, Ok(()));
}
