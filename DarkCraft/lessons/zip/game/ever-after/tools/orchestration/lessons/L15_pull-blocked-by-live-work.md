# L15: Pull blocked by live work

Area: Git

## Problem
git pull aborted because a live builder had uncommitted edits, and generated kit_api/*.txt files collided with incoming versions.

## Lesson
A shared working tree cannot be pulled safely while someone else is mid-edit.

## Fix
Orchestrator commits through git plumbing (commit-tree onto FETCH_HEAD, push) without touching the tree; builders back up generated kit_api files into work/ and git checkout -- them.
