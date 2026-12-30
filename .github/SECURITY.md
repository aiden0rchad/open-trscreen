# Security policy

## Reporting a vulnerability

Use [GitHub private vulnerability reporting](https://github.com/aiden0rchad/open-trscreen/security/advisories/new). Please don't open a public issue. Describe the version, how to reproduce it and what it allows.

## Scope

- **The player** runs as administrator and reads a file that normal programs can write. Anything that lets such a file do more than show pictures is a vulnerability.
- **The installer** and what it leaves behind, such as files a normal program could replace.
- **The editor,** when it opens a damaged or malicious file.

The programs aren't code-signed. That's a known limit.
