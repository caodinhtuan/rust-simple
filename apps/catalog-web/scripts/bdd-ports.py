#!/usr/bin/env python3
"""Select available service ports and pick ChromeDriver's port before launch."""
import socket
import sys

def available(port):
    try:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', port))
        return True
    except OSError:
        return False

def ephemeral(excluded):
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    if port in excluded:
        return ephemeral(excluded)
    return port

def service_port(requested, default, excluded):
    if requested:
        port = int(requested)
        if not 1 <= port <= 65535 or port in excluded:
            raise SystemExit('Configured BDD ports must be distinct valid ports')
        if not available(port):
            raise SystemExit(f'BDD port 127.0.0.1:{port} unavailable')
        return port

    if default not in excluded and available(default):
        return default

    port = ephemeral(excluded)
    print(
        f'BDD default port 127.0.0.1:{default} unavailable; '
        f'using 127.0.0.1:{port}',
        file=sys.stderr,
    )
    return port

args = sys.argv[1:]
mode = args.pop(0) if args else ''

if mode == 'select':
    api_requested, web_requested = args
    api = service_port(api_requested, 3303, set())
    web = service_port(web_requested, 8083, {api})
    print(api, web)
else:
    _, api, web, *rest = [mode, *args]
    api, web = int(api), int(web)
    if api == web or not all(1 <= port <= 65535 for port in (api, web)):
        raise SystemExit('API and web ports must be distinct valid ports')

if mode == 'check':
    for port in (api, web):
        if not available(port):
            raise SystemExit(f'BDD port 127.0.0.1:{port} unavailable')
elif mode == 'driver':
    explicit = rest[0] if rest else ''
    candidates = [int(explicit)] if explicit else range(4446, 4547)
    for port in candidates:
        if port not in (api, web) and 1 <= port <= 65535 and available(port):
            print(port)
            break
    else:
        raise SystemExit('No available distinct ChromeDriver port')
elif mode != 'select':
    raise SystemExit('Expected select, check or driver')
