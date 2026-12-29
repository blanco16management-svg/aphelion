# The pretend app: writes down the link it was started with, and whether there was anything after it.
($args -join ' | ') | Add-Content (Join-Path $env:TEMP 'aphelion-links.txt')
