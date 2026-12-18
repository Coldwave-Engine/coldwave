#!/bin/sh
# Attach, set a breakpoint on line 6, seek to step 60, ask the debugger's state.
FROST="${FROST:-../../../../target/debug/ven}"
{
  echo '{"jsonrpc":"2.0","id":1,"method":"debug.attach","params":{}}'
  echo '{"jsonrpc":"2.0","id":2,"method":"debug.breakpoints","params":{"file":"main.luau","lines":[6]}}'
  echo '{"jsonrpc":"2.0","id":3,"method":"game.seek","params":{"step":60}}'
  echo '{"jsonrpc":"2.0","id":4,"method":"debug.state","params":{}}'
  echo '{"jsonrpc":"2.0","id":5,"method":"input.set","params":{"player":0,"action":"go","value":1}}'
  echo '{"jsonrpc":"2.0","id":6,"method":"game.step","params":{"steps":10}}'
  sleep 1
  echo '{"jsonrpc":"2.0","id":7,"method":"debug.detach","params":{}}'
  sleep 1
} | "$FROST" serve game.toml
