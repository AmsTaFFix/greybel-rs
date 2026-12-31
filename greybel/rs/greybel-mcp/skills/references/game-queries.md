# Queries for the player's game

Short programs that read the game's state and change nothing. Run one with `run` and `in_game: true`, or evaluate its lines in a `repl` session with `in_game: true` to look further step by step; `run` needs the `run` toolset and sessions the `session` toolset, as on a server started with `greybel mcp --allow-game --tools all`. Replace the example values (`12.12.12.12`, `192.168.0.2`, `example.com`) with the ones the user names. Every snippet also runs in the simulated world, so try one there first when unsure.

## A network: router, ports and services

```greyscript
ip = "12.12.12.12"
router = get_router(ip)
if router == null then exit("No router responds at " + ip + ".")
print("Router " + router.public_ip + " (LAN " + router.local_ip + "), ESSID " + router.essid_name + ", kernel " + router.kernel_version)
for port in router.used_ports
  state = "open"
  if port.is_closed then state = "closed"
  print(port.port_number + " " + state + " " + router.port_info(port) + " -> " + port.get_lan_ip)
end for
```

`port_info` returns the service name and version, such as `ssh 1.0.5`; `get_lan_ip` is the computer that serves the port.

## The devices behind a router

```greyscript
router = get_router("12.12.12.12")
if router == null then exit("No router responds.")
print("Devices: " + router.devices_lan_ip.join(", "))
print("Firewall rules: " + router.firewall_rules.len)
for rule in router.firewall_rules
  print(rule)
end for
```

## Who owns an address or a domain

```greyscript
ip = "12.12.12.12"
if not is_valid_ip(ip) then ip = nslookup(ip)
print(whois(ip))
```

`nslookup("example.com")` returns the address of a domain, `whois` its registration: domain, administrator, email and phone.

## A computer of a network

```greyscript
router = get_router("12.12.12.12")
if router == null then exit("No router responds.")
ports = router.device_ports("192.168.0.2")
if typeof(ports) != "list" then exit("The computer can't be reached: " + str(ports))
for port in ports
  print(port.port_number + " " + router.port_info(port))
end for
```

`device_ports` lists only the ports of one computer; an empty list means it serves nothing. It returns `null` or an `... is unreachable` text instead of a list when the computer can't be reached.

## The player's own computer

```greyscript
computer = get_shell.host_computer
print("Name " + computer.get_name + ", public " + computer.public_ip + ", LAN " + computer.local_ip + ", user " + active_user)
print(computer.network_devices)
print(computer.show_procs)
```

## Files and folders

```greyscript
folder = get_shell.host_computer.File("/home")
if folder == null then exit("There is no such folder.")
for item in folder.get_folders + folder.get_files
  print(item.permissions + " " + item.owner + " " + item.size + " " + item.path)
end for
```

`get_folders` and `get_files` return `Permission denied: ...` instead of a list for a folder the user can't read, so check `typeof` before iterating when walking deeper.

## Rules

- Read only by default. Get the user's approval before anything that changes the save: deleting or writing files, changing passwords, starting or killing processes, attacking a network, or spending money.
- Report what the program printed, then explain it: which ports are open and what they serve, who owns an address, what changed since an earlier query.
- A query the game rejects usually names a value the user should check: a wrong address, a computer that is off, or missing permissions.
