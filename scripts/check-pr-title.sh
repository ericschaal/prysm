#!/usr/bin/env bash

pattern='^(feat|fix|perf|revert|docs|style|chore|refactor|test|build|ci)(\([^()]+\))?!?: .+'
if [[ "$TITLE" =~ $pattern ]]; then
  echo "Title is a Conventional Commit: $TITLE"
  exit 0
fi
{
  echo "The pull request title is not a Conventional Commit:"
  echo "  $TITLE"
  echo
  echo "Expected: <type>(<scope>)!: <description>, the scope and the ! optional."
  echo "Types: feat, fix, perf, revert, docs, style, chore, refactor, test, build, ci."
  echo "Example: fix(webos-link): reject an empty host"
  echo
  echo "The title becomes the squash commit and the changelog line."
  echo "Edit the title and this check runs again."
} >&2
exit 1
