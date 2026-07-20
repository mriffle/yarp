#!/bin/sh

set -eu

# The image is a single-purpose CLI: Docker arguments are YARP arguments.
# Retain compatibility with the historical `image yarp ...` invocation.
if [ "$#" -gt 0 ] && [ "$1" = "yarp" ]; then
    shift
fi

exec /usr/local/bin/yarp "$@"
