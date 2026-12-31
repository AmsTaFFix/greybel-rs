use greyhack_behaviour::{
    NetworkEffect, RENTAL_ADMIN_PRICE, RentalDeviceTable, SubscriptionKind,
    calculate_net_speed_price, calculate_rental_price,
};

#[test]
fn should_decide_what_a_payment_does_to_its_networks() {
    use NetworkEffect::{Disable, Enable, Skip};

    assert_eq!(SubscriptionKind::Bank.network_effect(true), Skip);
    assert_eq!(SubscriptionKind::Bank.network_effect(false), Skip);
    assert_eq!(SubscriptionKind::Rented.network_effect(true), Enable);
    assert_eq!(SubscriptionKind::Rented.network_effect(false), Disable);
    assert_eq!(SubscriptionKind::Admin.network_effect(true), Enable);
    assert_eq!(SubscriptionKind::Admin.network_effect(false), Skip);
}

#[test]
fn should_price_the_speed_packs() {
    assert_eq!(
        [3, 6, 12, 20, 25].map(calculate_net_speed_price),
        [10, 25, 40, 60, 170]
    );
    assert_eq!(calculate_net_speed_price(7), 7);
}

#[test]
fn should_price_a_rented_network() {
    let devices = RentalDeviceTable {
        computers: 2,
        routers: 3,
        hubs: 1,
        switches: 2,
    };

    assert_eq!(
        calculate_rental_price(devices, false, 6),
        2 * 75 + 3 * 50 + 35 + 2 * 40 + 25
    );
    assert_eq!(
        calculate_rental_price(devices, true, 6),
        calculate_rental_price(devices, false, 6) + RENTAL_ADMIN_PRICE
    );
    assert_eq!(
        calculate_rental_price(RentalDeviceTable::default(), false, 25),
        170
    );
}
