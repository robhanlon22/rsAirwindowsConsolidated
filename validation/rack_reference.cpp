// Run the original block buffers, mode switch and mono/poly callbacks against
// the packaged module. The SDK supplies the actual voltage and parameter types.
#include <rack.hpp>
#include "effects.inc"
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdio>
#include <memory>

using namespace rack;

namespace
{
struct Original
{
    static constexpr unsigned nAWRackParams = 10, MAX_POLY = 16;
    using ProcessArgs = engine::Module::ProcessArgs;
#include "rack.inc"
    PolyphonyMode polyphonyMode;
    engine::Input inputs[NUM_INPUTS];
    engine::Output outputs[NUM_OUTPUTS];
    engine::Param params[NUM_PARAMS];
    engine::Param *paramQuantities[nAWRackParams];
    std::unique_ptr<AirwinConsolidatedBase> airwin;
    std::array<std::unique_ptr<AirwinConsolidatedBase>, MAX_POLY> poly_airwin;
};

template <class Effect>
void compare(plugin::Model *model, const char *name, int count, float rate, int mode, int block,
             int cv)
{
    AirwinConsolidatedBase::defaultSampleRate = rate;
    Original old;
    old.nParams = count;
    old.polyphonyMode = static_cast<Original::PolyphonyMode>(mode);
    old.blockSize = block;
    old.airwin = std::make_unique<Effect>(0);
    for (auto &voice : old.poly_airwin)
        voice = std::make_unique<Effect>(0);
    for (int i = 0; i < count; ++i)
        old.paramQuantities[i] = &old.params[i];

    std::unique_ptr<engine::Module> current(model->createModule());
    auto state = current->dataToJson();
    json_object_set_new(state, "airwindowSelectedFX", json_string(name));
    json_object_set_new(state, "polyphonyMode", json_integer(mode));
    json_object_set_new(state, "blockSize", json_integer(block));
    current->dataFromJson(state);
    json_decref(state);
    current->onSampleRateChange({rate, 1 / rate});
    for (int side : {0, 1})
        old.outputs[side].channels = current->outputs[side].channels = 1;

    // The old MixMaster callback advertises the channel count of the larger
    // input cable. Use two full cables where both versions represent 16 pairs.
    const bool paired = mode == Original::POLYPHONIC_MIXMASTER ||
                        mode == Original::MIXMASTER_TO_STEREO_POLY;
    for (int t = 0; t < block * 4; ++t)
    {
        auto set = [&](int index, float value) {
            old.params[index].setValue(value);
            current->params[index].setValue(value);
        };
        set(Original::IN_LEVEL, 0.47f + (t % 8) * 0.05f);
        set(Original::OUT_LEVEL, 0.96f - (t % 5) * 0.125f);
        // Modulate between boundaries, returning to the same target on the
        // last frame. rsAirwindows deliberately smooths changes in that target.
        const int phase = t % block;
        for (int i = 0; i < count; ++i)
        {
            set(i, 0.25f + (phase + 3 * i) % 11 * 0.05f);
            set(Original::ATTENUVERTER_0 + i, i ? 0.875f : -0.75f);
        }
        for (int p = 0; p < 2 + count; ++p)
        {
            int channels = p >= 2 ? cv : (p == 1 && !paired && cv == 0 ? 0 : 16);
            old.inputs[p].channels = current->inputs[p].channels = channels;
            for (int c = 0; c < channels; ++c)
            {
                int tick = p < 2 ? t : phase;
                float x = ((17 * tick + 7 * p + 11 * c) % 89 - 44) * 0.125f;
                old.inputs[p].setVoltage(x, c);
                current->inputs[p].setVoltage(x, c);
            }
        }
        engine::Module::ProcessArgs args{rate, 1 / rate, t};
        old.render(args);
        current->process(args);
        for (int side : {0, 1})
        {
            auto &before = old.outputs[side];
            auto &after = current->outputs[side];
            assert(before.getChannels() == after.getChannels());
            for (int c = 0; c < before.getChannels(); ++c)
            {
                if (before.getVoltage(c) != after.getVoltage(c))
                {
                    std::fprintf(stderr, "%s %.0f Hz mode %d block %d CV %d frame %d port %d "
                                         "channel %d: original %.9g, Rust %.9g\n",
                                 name, rate, mode, block, cv, t, side, c, before.getVoltage(c),
                                 after.getVoltage(c));
                    std::abort();
                }
            }
        }
    }
}
} // namespace

void compareOriginal(plugin::Model *model)
{
    using namespace airwinconsolidated;
    int cases = 0;
    for (float rate : {44100.f, 48000.f, 96000.f, 192000.f})
        for (int mode = 0; mode < 6; ++mode)
            for (int block : {4, 8, 16, 32, 64})
                for (int cv : {0, 1, 16})
                {
                    compare<DCVoltage::DCVoltage>(model, "DCVoltage", 1, rate, mode, block, cv);
                    compare<BitShiftPan::BitShiftPan>(model, "BitShiftPan", 2, rate, mode, block, cv);
                    cases += 2;
                }
    std::printf("Matched %d original Rack renders at port precision.\n", cases);
}
