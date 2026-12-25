- **A property that fails a health check is no longer said not to have run.** A property that
  failed a health check, gave up or was stopped leaves no result behind, and `proptastic run` said
  the build ran no test by its name and to delete the manifest, which changed nothing. It now says
  the property started but ended before its tries were done, and that the build's output says why.
