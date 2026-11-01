#!/usr/bin/env bash
# ssm.sh <instance-id> <shell script string>  -> prints stdout, exits with remote status
set -euo pipefail
export AWS_REGION=ap-south-1
iid=$1; cmd=$2
params=$(python3 -c 'import json,sys; print(json.dumps({"commands":[sys.argv[1]],"executionTimeout":["3600"]}))' "$cmd")
cid=$(aws ssm send-command --instance-ids "$iid" --document-name AWS-RunShellScript --parameters "$params" --query Command.CommandId --output text)
while :; do
  st=$(aws ssm get-command-invocation --command-id "$cid" --instance-id "$iid" --query Status --output text 2>/dev/null || echo Pending)
  case $st in Pending|InProgress|Delayed) sleep 2;; *) break;; esac
done
aws ssm get-command-invocation --command-id "$cid" --instance-id "$iid" --query StandardOutputContent --output text
if [ "$st" != Success ]; then aws ssm get-command-invocation --command-id "$cid" --instance-id "$iid" --query StandardErrorContent --output text >&2; exit 1; fi
