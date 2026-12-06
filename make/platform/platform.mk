# Selects the make file of the system that runs make (docs/spec/hosts.md#structure-checks). A Makefile includes this file and
# then holds no condition on the system and calls no tool of one system: the file make/platform/<os>/<os>.mk beside the including
# Makefile defines the variables and targets that differ by system.
#
# SYSTEM is the system that runs make: Windows_NT, the value that Windows gives the environment variable OS, or the name that
# uname -s prints, such as Darwin or Linux. A value on the command line selects the file of another system, whose commands make -n
# prints.
ifeq ($(OS),Windows_NT)
SYSTEM := Windows_NT
else
SYSTEM := $(shell uname -s)
endif
PLATFORM_OS_Darwin := darwin
PLATFORM_OS_Linux := linux
PLATFORM_OS_Windows_NT := windows
PLATFORM_OS := $(PLATFORM_OS_$(SYSTEM))
# The folder of the Makefile that includes this file, the first in MAKEFILE_LIST.
PLATFORM_MAKE := $(dir $(firstword $(MAKEFILE_LIST)))make/platform/$(PLATFORM_OS)/$(PLATFORM_OS).mk
ifeq ($(PLATFORM_OS),)
$(error make targets are not implemented on $(SYSTEM))
endif
ifeq ($(wildcard $(PLATFORM_MAKE)),)
$(error make targets are not implemented on $(PLATFORM_OS))
endif
include $(PLATFORM_MAKE)
