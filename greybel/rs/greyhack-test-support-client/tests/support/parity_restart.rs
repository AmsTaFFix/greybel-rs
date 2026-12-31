use greyhack_test_support_client::protocol::test_support::{LanNodeKind, NetworkSnapshot};

use super::remote::format_script_string;

pub const STATE: &str = "pc = get_shell.host_computer
print [pc.active_net_card, pc.public_ip, pc.local_ip, pc.network_gateway]
names = []
for line in pc.show_procs.split(char(10))
  names.push(line.split(\" \")[-1])
end for
names.sort
print names";

pub struct WifiRouter {
    pub bssid: String,
    pub essid: String,
    pub password: String,
    pub local_ip: String,
}

pub fn find_wifi_router(snapshot: &NetworkSnapshot, index: usize) -> Option<WifiRouter> {
    let LanNodeKind::Router(router) = &snapshot.nodes[index].node else {
        return None;
    };

    Some(WifiRouter {
        bssid: router.bssid.as_ref()?.clone(),
        essid: router.essid.as_ref()?.clone(),
        password: router.wifi_password.clone(),
        local_ip: snapshot.nodes[index].local_ip.clone(),
    })
}

pub fn find_router_pair(snapshot: &NetworkSnapshot) -> Option<(WifiRouter, WifiRouter)> {
    let lan = (1..snapshot.nodes.len()).find_map(|index| find_wifi_router(snapshot, index))?;

    Some((find_wifi_router(snapshot, 0)?, lan))
}

pub fn build_connect_script(router: &WifiRouter) -> String {
    format!(
        "print get_shell.host_computer.connect_wifi(\"wlan0\", {}, {}, {})\n{STATE}",
        format_script_string(&router.bssid),
        format_script_string(&router.essid),
        format_script_string(&router.password),
    )
}

pub const SETUP: &str = "root = get_shell(\"root\", \"test\")
pc = root.host_computer
print pc.create_user(\"other\", \"pw\")
print pc.create_folder(\"/home/other\", \"locked\")
pc.touch(home_dir, \"child.src\")
pc.File(home_dir + \"/child.src\").set_content(\"print(\"\"ran\"\")\")
print \"build=\" + root.build(home_dir + \"/child.src\", \"/home/other\")
print \"build=\" + root.build(home_dir + \"/child.src\", \"/home/other/locked\")
print pc.File(\"/home/other/child\").chmod(\"o-x\", 0)
print pc.File(\"/home/other/locked\").chmod(\"o-x\", 0)
print pc.File(\"/home/other/locked/child\").chmod(\"o-x\", 0)";

pub const LAUNCH_SCRIPT: &str = "sh = get_shell(\"other\", \"pw\")
print sh.launch(\"/home/other/child\")
print sh.launch(\"/home/other/locked/child\")
print sh.launch(\"/home/other/missing\")";

pub const SETUP_PARENT: &str = "root = get_shell(\"root\", \"test\")
pc = root.host_computer
pc.touch(home_dir, \"parent.src\")
pc.File(home_dir + \"/parent.src\").set_content(\"sh = get_shell(\"\"other\"\", \"\"pw\"\")\" + char(10) + \"print sh.launch(\"\"/home/other/child\"\")\")
print \"build=\" + root.build(home_dir + \"/parent.src\", \"/home/other\")";

pub const LAUNCH_PARENT_SCRIPT: &str = "sh = get_shell(\"other\", \"pw\")
print sh.launch(\"/home/other/parent\")";
