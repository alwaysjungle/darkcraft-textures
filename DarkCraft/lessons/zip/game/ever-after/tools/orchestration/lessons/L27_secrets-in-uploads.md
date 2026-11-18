# L27: Secrets in uploads

Area: Safety

## Problem
An uploaded file (AE.txt) ended with a live OpenAI API key.

## Lesson
Secrets in shared files are compromised the moment they are uploaded.

## Fix
Never use, copy or repeat the key; tell the user to revoke it; keep it out of every commit and note.
