# The SDK supplies the host ABI, compiler switches and .vcvplugin packer.
# Invoke through cargo xtask package rack to build the matching Rust library.
ifndef RUST_LIB
$(error Set RACK_DIR and run cargo xtask package rack from the workspace)
endif
SOURCES := src/bridge.cpp
OBJECTS := $(RUST_LIB)
EXTRA_CXXFLAGS += -std=c++17
EXTRA_FLAGS += -fno-unsafe-math-optimizations
include $(RACK_DIR)/arch.mk
ifdef ARCH_MAC
EXTRA_LDFLAGS += -framework CoreFoundation -framework Security -Wl,-exported_symbol,_init
EXTRA_FLAGS += -mmacosx-version-min=11.0
GUIDE_LIBS := -framework CoreFoundation -framework Security -framework OpenGL
endif
ifdef ARCH_LIN
EXTRA_LDFLAGS += -Wl,--exclude-libs,ALL
GUIDE_LIBS := -lGL
endif
DISTRIBUTABLES += build/notices
ZSTD_COMPRESSION_LEVEL ?= 9
include $(RACK_DIR)/plugin.mk

.PHONY: notices
dist: notices
notices:
	mkdir -p build/notices
	cp ../LICENSE ../THIRD_PARTY.md ../DEPENDENCIES.txt README.md build/notices/

HOST_SOURCES := ../validation/rack.cpp
ifdef RACK_REFERENCE
HOST_SOURCES += ../validation/rack_reference.cpp $(RACK_REFERENCE)/src/*.cpp $(RACK_REFERENCE)/src/autogen_airwin/*.cpp
HOST_FLAGS := -DRACK_REFERENCE -I$(RACK_REFERENCE) -ffp-contract=off -Wno-multichar -Wno-unused-value
endif

.PHONY: verify
verify:
	$(CXX) $(CXXFLAGS) $(HOST_FLAGS) $(HOST_SOURCES) -L$(RACK_DIR) -lRack -o build/host
	DYLD_LIBRARY_PATH=$(RACK_DIR) LD_LIBRARY_PATH=$(RACK_DIR) build/host ./dist/$(SLUG)/$(TARGET)

# Optional local NanoVG check. The supplied font stays outside the package.
ifdef RACK_GUIDE_FONT
.PHONY: guide
verify: guide
guide:
	$(CXX) $(CXXFLAGS) -DGL_SILENCE_DEPRECATION ../validation/rack_guide.cpp $(RUST_LIB) -L$(RACK_DIR) -lRack $(GUIDE_LIBS) -o build/guide
	DYLD_LIBRARY_PATH=$(RACK_DIR) LD_LIBRARY_PATH=$(RACK_DIR) build/guide "$(RACK_GUIDE_FONT)" build/guide.png
endif
