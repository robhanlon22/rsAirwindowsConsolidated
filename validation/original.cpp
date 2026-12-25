// Test-only AudioBuffer and host services for the pinned Consolidated callback.
// All processor code, trim arithmetic and the callback itself come from Git.
#include "effects.inc"
#include <algorithm>
#include <array>
#include <iomanip>
#include <iostream>
#include <type_traits>

constexpr int frames = 23;
namespace juce
{
struct ScopedNoDenormals
{
};
struct FloatVectorOperations
{
    template <class T> static void copy(T *out, const T *in, int n)
    {
        if (out != in)
            std::copy_n(in, n, out);
    }
};

template <class T> struct AudioBuffer
{
    int channels;
    T plane[2][frames]{};
    int getNumChannels() const { return channels; }
    int getNumSamples() const { return frames; }
    const T *getReadPointer(int ch) const { return plane[ch]; }
    T *getWritePointer(int ch) { return plane[ch]; }
    void clear(int ch, int start, int n) { std::fill_n(plane[ch] + start, n, T(0)); }
    void copyFrom(int ch, int start, const AudioBuffer &b, int src, int offset, int n)
    {
        std::copy_n(b.plane[src] + offset, n, plane[ch] + start);
    }
    void addFrom(int ch, int start, const AudioBuffer &b, int src, int offset, int n)
    {
        for (int i = 0; i < n; ++i)
            plane[ch][start + i] += b.plane[src][offset + i];
    }
    void applyGain(T gain)
    {
        for (int ch = 0; ch < channels; ++ch)
            for (auto &sample : plane[ch])
                sample *= gain;
    }
};
} // namespace juce

struct Bus
{
    int n;
    int getNumberOfChannels() const { return n; }
};
struct Parameter
{
    float value{};
    float get() const { return value; }
};
struct Trim : Parameter
{
#include "gain.inc"
};
struct ResetTypeMsg
{
    int type, toIndex;
};
struct Empty
{
    bool pop(ResetTypeMsg &) { return false; }
};
struct MonoBehaviourParameter
{
    enum
    {
        LeftOnly,
        LeftRightSum
    };
};
template <class T> struct Buffers
{
    juce::AudioBuffer<T> *monoBuffer;
    bool isValid() const { return monoBuffer != nullptr; }
};
template <class Sample> struct Host
{
    Bus input, output;
    Bus *getBus(bool in, int) { return in ? &input : &output; }
    int getMainBusNumInputChannels() const { return input.n; }
    int getTotalNumOutputChannels() const { return output.n; }
    Empty resetType;
    void setAWProcessorTo(int, bool) { std::abort(); } // No queued changes.
    bool isPlaying = false;
    AirwinConsolidatedBase *awProcessor;
    Parameter *bypassParam;
    Trim *inLev;
    Trim *outLev;
    int *monoBehaviourParameter;
    static constexpr int nAWParams = 10;
    int nProcessorParams;
    Parameter *fxParams[nAWParams]{};
    juce::AudioBuffer<Sample> scratch{1};
    Buffers<Sample> processing{&scratch};
    template <class T> Buffers<T> &getPrecisionDependantProcessing() { return processing; }
    template <class T> void render(juce::AudioBuffer<T> &buffer)
#include "callback.inc"
};

template <class T, class Effect> void check(const char *name, std::initializer_list<float> params)
{
    for (int rate : {44100, 48000, 96000, 192000})
    {
        for (int layout = 0; layout < 4; ++layout)
        {
            for (int mode = 0; mode < 5; ++mode)
            {
                AirwinConsolidatedBase::defaultSampleRate = rate;
                Effect effect(0);
                int ins = layout == 0 ? 2 : 1;
                int outs = layout < 2 ? 2 : 1;
                int mix = layout == 3;
                Parameter bypass{float(mode == 4)};
                Trim in, out;
                in.value = mode == 0 ? Trim::defaultVal : mode == 1 ? 0.50119f : 0.6567f;
                out.value = mode == 0 ? Trim::defaultVal : mode == 3 ? 0.0f : 0.3637f;
                Host<T> h{{ins},   {outs}, {},   false, &effect,
                          &bypass, &in,    &out, &mix,  int(params.size())};
                Parameter values[10];
                int index = 0;
                for (float p : params)
                {
                    values[index].value = p;
                    h.fxParams[index] = &values[index];
                    ++index;
                }
                juce::AudioBuffer<T> block{outs};
                for (int i = 0; i < frames; ++i)
                {
                    block.plane[0][i] = T(i * 7 % 31 - 15.25) / 64;
                    block.plane[1][i] = T(i * 5 % 23 - 10.75) / 32;
                }
                std::cout << name << ' ' << rate << ' ' << sizeof(T) << ' ' << layout << ' '
                          << bypass.value << ' ' << in.value << ' ' << out.value;
                for (auto p : params)
                    std::cout << ' ' << p;
                h.render(block);
                for (int ch = 0; ch < outs; ++ch)
                    for (auto x : block.plane[ch])
                        std::cout << ' ' << x;
                std::cout << '\n';
            }
        }
    }
}

template <class T> void run()
{
    using namespace airwinconsolidated;
    check<T, BitShiftGain::BitShiftGain>("BitShiftGain", {0.5625f});
    check<T, BitShiftPan::BitShiftPan>("BitShiftPan", {0.5f, 0.25f});
    check<T, LeftoMono::LeftoMono>("LeftoMono", {});
    check<T, RightoMono::RightoMono>("RightoMono", {});
    check<T, DCVoltage::DCVoltage>("DCVoltage", {0.59375f});
    check<T, PurestGain::PurestGain>("PurestGain", {0.5f, 1.0f});
}
int main()
{
    std::cout << std::setprecision(17);
    run<float>();
    run<double>();
}
