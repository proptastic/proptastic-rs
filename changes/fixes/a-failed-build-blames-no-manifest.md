- **A build that fails no longer says a property is gone.** When the build failed before a property
  could run, `proptastic run` also said the build ran no test by its name, and to delete the
  manifest if it was renamed. It now says only that the build failed, and names what didn't run
  where other properties did.
