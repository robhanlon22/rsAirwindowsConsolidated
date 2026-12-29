// A minimal Rack SDK host for the packaged module. No audio device or Rack install.
#include <rack.hpp>
#include <dlfcn.h>
#include <cassert>
#include <cstdio>
#include <memory>
#include <string>

using namespace rack;

#ifdef RACK_REFERENCE
void compareOriginal(plugin::Model *model);
#endif

static void check(plugin::Model *model)
{
    std::unique_ptr<engine::Module> effect(model->createModule());
    assert(effect && effect->params.size() == 51);
    assert(effect->inputs.size() == 12 && effect->outputs.size() == 2);
    auto state = effect->dataToJson();
    assert(std::string(json_string_value(json_object_get(state, "airwindowSelectedFX"))) ==
           "Galactic");
    json_object_set_new(state, "airwindowSelectedFX", json_string("BitShiftGain"));
    json_object_set_new(state, "polyphonyMode", json_integer(1));
    json_object_set_new(state, "blockSize", json_integer(8));
    json_object_set_new(state, "lockedType", json_true());
    effect->dataFromJson(state);
    auto saved = effect->dataToJson();
    assert(json_equal(saved, state));
    json_decref(saved);
    effect->params[0].setValue(0.5f);
    for (auto &out : effect->outputs)
        out.channels = 1;
    for (float rate : {44100.f, 48000.f, 96000.f, 192000.f})
    {
        effect->onSampleRateChange({rate, 1 / rate});
        effect->inputs[0].channels = 16;
        for (int c = 0; c < 16; c++)
            effect->inputs[0].setVoltage(0.25f * (c + 1), c);
        for (int i = 0; i < 32; ++i)
        {
            effect->process({rate, 1 / rate, i});
            for (auto &out : effect->outputs)
            {
                assert(out.getChannels() == 16);
                for (int c = 0; c < 16; ++c)
                    assert(std::abs(out.getVoltage(c) - (i < 7 ? 0.f : 0.25f * (c + 1))) < 1e-6f);
            }
        }
    }
    // Missing optional effects stay round-trippable without silently
    // loading the default or processing through the previous processor.
    json_object_set_new(state, "airwindowSelectedFX", json_string("UnavailableEffect"));
    effect->dataFromJson(state);
    saved = effect->dataToJson();
    assert(json_equal(saved, state));
    json_decref(saved);
    effect->process({192000.f, 1 / 192000.f, 32});
    for (auto &out : effect->outputs)
        assert(out.getVoltage(0) == 0.f);
    json_object_set_new(state, "airwindowSelectedFX", json_string("ConsoleX3"));
    json_object_set_new(state, "polyphonyMode", json_integer(999));
    json_object_set_new(state, "blockSize", json_integer(1024));
    effect->dataFromJson(state);
    saved = effect->dataToJson();
    assert(std::string(json_string_value(json_object_get(saved, "airwindowSelectedFX"))) ==
           "ConsoleX3");
    assert(json_integer_value(json_object_get(saved, "polyphonyMode")) == 0);
    assert(json_integer_value(json_object_get(saved, "blockSize")) == 4);
    assert(effect->paramQuantities[35]->name == "Fader");
    assert(effect->paramQuantities[36]->name == "Unused");
    json_object_set_new(state, "airwindowSelectedFX", json_string("ConsoleXPre"));
    effect->dataFromJson(state);
    assert(effect->paramQuantities[50]->name == "Fader");
    json_decref(state);
    json_decref(saved);
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    auto library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!library)
    {
        fprintf(stderr, "%s\n", dlerror());
        return 1;
    }
    auto start = reinterpret_cast<decltype(&::init)>(dlsym(library, "init"));
    assert(start);
    {
        plugin::Plugin plugin;
        start(&plugin);
        assert(plugin.models.size() == 1);
        auto model = plugin.models.front();
        assert(model->slug == "Consolidated");
        check(model);
#ifdef RACK_REFERENCE
        compareOriginal(model);
#endif
    }
    dlclose(library);
    puts("Rack SDK host passed. Patch round trip, 16 channels, 4 rates, malformed settings and "
         "ConsoleX3 and ConsoleXPre.");
}
