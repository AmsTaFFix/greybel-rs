use duplex_transport::Error;
use greybel_test_support::local::run_local;

use crate::support::program::{
    CoinGetReward, CoinSetAddress, EconomyFailure, Failure, ScriptFailure,
};
use crate::support::server::create_ether;
use crate::support::{connect, create_server_with_ether};

#[test]
fn should_refuse_a_coin_operation_once_its_computer_is_offline() {
    run_local(async {
        let server = create_server_with_ether();
        let runtime = connect(&server);
        let session = runtime.start("/bin/coin").await;
        let coin = create_ether(&runtime, &session).await;

        server
            .change_world(async |world| {
                let player = world.handle.player();

                for (index, mut card) in world
                    .modules
                    .core
                    .networks
                    .net_cards
                    .list_net_cards(player)
                    .await
                    .unwrap()
                    .into_iter()
                    .enumerate()
                {
                    card.active = false;
                    world
                        .modules
                        .core
                        .networks
                        .net_cards
                        .save_net_card(player, index, &card)
                        .await
                        .unwrap();
                }
            })
            .await;

        let reward = runtime
            .channel
            .send(&CoinGetReward {
                program: session.program,
                coin,
            })
            .expect("the read is sent")
            .await;

        assert_eq!(
            reward,
            Err(Error::Failure(ScriptFailure::Refused(Failure::Economy(
                EconomyFailure::NoInternet
            ))))
        );
    });
}

#[test]
fn should_set_a_coin_address_only_where_a_network_is() {
    run_local(async {
        let server = create_server_with_ether();
        let runtime = connect(&server);
        let session = runtime.start("/bin/coin").await;
        let coin = create_ether(&runtime, &session).await;
        let mut responses = Vec::new();

        for address in ["1.2.3.4", "100.64.0.1", "nowhere.test"] {
            let response = runtime
                .channel
                .send(&CoinSetAddress {
                    program: session.program,
                    coin,
                    address: address.into(),
                })
                .expect("the change is sent")
                .await;

            responses.push(response);
        }

        assert_eq!(
            responses,
            [
                Ok(Some(true)),
                Err(Error::Failure(ScriptFailure::Refused(Failure::Economy(
                    EconomyFailure::UnknownAddress("100.64.0.1".to_owned())
                )))),
                Err(Error::Failure(ScriptFailure::Refused(Failure::Economy(
                    EconomyFailure::UnknownAddress("nowhere.test".to_owned())
                )))),
            ]
        );
    });
}
