- **A backup no longer puts the server's recent changes at risk.** After serving a backup, the
  server lost the lock on its database: another program opening the database directly could then
  delete the file the server was still writing to, and a restart lost those changes. Upgrade the
  server to be protected.
