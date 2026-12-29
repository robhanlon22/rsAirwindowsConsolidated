// Rack 2 exposes a C++ class API. Only SDK widgets, cables and patch keys live
// here. The Rust library owns the catalog, parameter text, polyphony and DSP.
#include <rack.hpp>
#include <atomic>
#include <map>
#include <mutex>

using namespace rack;
namespace
{
constexpr unsigned Channels = 16, Panel = 10, Controls = 37;
constexpr uint32_t MissingEffect = UINT32_MAX;
static_assert(engine::PORT_MAX_CHANNELS == Channels);

struct Core;
struct PortFrame
{
    uint32_t channels;
    float volts[Channels];
};
struct AudioFrame
{
    PortFrame inputs[2], cv[Panel];
    float knobs[Controls], atten[Panel];
    float inputGain, outputGain;
    PortFrame outputs[2];
};
static_assert(sizeof(AudioFrame) == 1148);

extern "C"
{
    Core *awc_new();
    void awc_free(Core *);
    bool awc_prepare(const Core *, uint32_t, uint32_t, uint32_t, float);
    void awc_process(const Core *, AudioFrame *);
    uint32_t awc_count();
    uint32_t awc_find(const char *);
    uint32_t awc_params(uint32_t);
    float awc_default(uint32_t, uint32_t);
    size_t awc_text(uint32_t, uint32_t, uint32_t, float, char *, size_t);
    float awc_parse(uint32_t, uint32_t, const char *);
    size_t awc_list(uint32_t, bool, const char *, uint32_t *, size_t);
}

enum Field
{
    Name,
    Category,
    Summary,
    Label,
    Display,
    Notes,
    SignalPath,
    Article
};
std::string text(unsigned id, Field field, unsigned param = 0, float value = 0)
{
    char buf[512] = {};
    auto length = awc_text(id, field, param, value, buf, sizeof(buf));
    if (length < sizeof(buf))
        return buf;
    std::vector<char> full(length + 1);
    awc_text(id, field, param, value, full.data(), full.size());
    return full.data();
}

// Keep the two historical holes at 10 and 21. The extra Console parameters
// follow the two trims and are independent of the ten panel cables.
enum
{
    Depth = 11,
    InputTrim = 22,
    OutputTrim,
    Extra
};
int knob(unsigned i) { return i < Panel ? i : Extra + i - Panel; }

struct Parameter : engine::ParamQuantity
{
    unsigned slot = 0;
    std::string getDisplayValueString() override;
    void setDisplayValueString(std::string s) override;
};
struct Consolidated : engine::Module
{
    Core *core = awc_new();
    AudioFrame frame{};
    std::atomic<unsigned> id{awc_find("Galactic")}, mode{0}, size{4}, collection{0};
    std::atomic<float> rate{0.f};
    std::atomic<bool> locked{false}, randomizeEffect{false}, ranked{false}, ready{true};

    // Keep an unavailable patch name through save/reload. Only control and
    // UI operations touch the string. Audio receives a silent Rust bank.
    std::mutex missingMutex;
    std::string missingName;
    std::string selectedName()
    {
        const auto current = id.load();
        if (current != MissingEffect)
            return text(current, Name);
        std::lock_guard<std::mutex> lock(missingMutex);
        return missingName;
    }

    Consolidated()
    {
        config(Extra + Controls - Panel, 2 + Panel, 2, 0);
        for (unsigned ch = 0; ch < 2; ++ch)
        {
            configInput(ch, ch == 0 ? "Left / mono" : "Right");
            configOutput(ch, ch == 0 ? "Left" : "Right");
            configBypass(ch, ch);
            configParam(ch ? 21 : 10, 0, 1, 0, "Reserved")->randomizeEnabled = false;
            configParam(InputTrim + ch, 0, 1, 1, ch ? "Output" : "Input", "%", 0, 100)
                ->randomizeEnabled = false;
        }
        for (unsigned i = 0; i < Controls; ++i)
        {
            auto q = configParam<Parameter>(knob(i), 0, 1, 0, "Effect");
            q->slot = i;
            q->smoothEnabled = i < Panel;
            if (i < Panel)
            {
                configParam(Depth + i, -1, 1, 0, "Depth")->randomizeEnabled = false;
                configInput(2 + i, "CV");
            }
        }
        select(id, true);
    }
    ~Consolidated() override { awc_free(core); }

    void prepare()
    {
        if (rate > 0)
            ready = awc_prepare(core, id, mode, size, rate);
    }
    void select(unsigned next, bool reset)
    {
        id = next;
        for (unsigned i = 0; i < Controls; ++i)
        {
            auto q = paramQuantities[knob(i)];
            q->name = text(next, Label, i);
            q->defaultValue = awc_default(next, i);
            q->randomizeEnabled = i < awc_params(next);
            if (reset)
                params[knob(i)].setValue(q->defaultValue);
            if (i < Panel)
            {
                paramQuantities[Depth + i]->name = q->name + " depth";
                inputInfos[2 + i]->name = q->name + " CV";
            }
        }
        prepare();
    }
    void onSampleRateChange(const SampleRateChangeEvent &e) override
    {
        rate = e.sampleRate;
        prepare();
    }
    void onReset(const ResetEvent &e) override
    {
        engine::Module::onReset(e);
        select(awc_find("Galactic"), true);
    }
    void onRandomize(const RandomizeEvent &e) override
    {
        if (!locked && randomizeEffect)
            select(random::u32() % awc_count(), true);
        engine::Module::onRandomize(e);
    }
    void process(const ProcessArgs &) override
    {
        for (unsigned j = 0; j < 2 + Panel; ++j)
        {
            auto &dest = j < 2 ? frame.inputs[j] : frame.cv[j - 2];
            dest.channels = inputs[j].getChannels();
            inputs[j].readVoltages(dest.volts);
        }
        for (unsigned i = 0; i < Controls; ++i)
            frame.knobs[i] = params[knob(i)].getValue();
        for (unsigned i = 0; i < Panel; ++i)
            frame.atten[i] = params[Depth + i].getValue();
        frame.inputGain = params[InputTrim].getValue();
        frame.outputGain = params[OutputTrim].getValue();
        awc_process(core, &frame);
        for (unsigned i = 0; i < 2; ++i)
        {
            outputs[i].setChannels(frame.outputs[i].channels);
            outputs[i].writeVoltages(frame.outputs[i].volts);
        }
    }
    json_t *dataToJson() override
    {
        auto state = json_object();
        json_object_set_new(state, "airwindowSelectedFX", json_string(selectedName().c_str()));
        json_object_set_new(state, "polyphonyMode", json_integer(mode));
        json_object_set_new(state, "lockedType", json_boolean(locked));
        json_object_set_new(state, "randomizeFX", json_boolean(randomizeEffect));
        json_object_set_new(state, "blockSize", json_integer(size));
        json_object_set_new(state, "collection", json_integer(collection));
        json_object_set_new(state, "ranked", json_boolean(ranked));
        return state;
    }
    void dataFromJson(json_t *state) override
    {
        auto get = [state](const char *key) { return json_object_get(state, key); };
        auto poly = get("polyphonyMode");
        auto n = json_is_integer(poly) ? json_integer_value(poly) : json_is_true(get("polyphonic"));
        mode = n >= 0 && n <= 5 ? n : 0;
        auto block = json_integer_value(get("blockSize"));
        size = block >= 4 && block <= 64 && !(block & (block - 1)) ? block : 4;
        auto c = json_integer_value(get("collection"));
        collection = c >= 0 && c <= 4 ? c : 0;
        locked = json_is_true(get("lockedType"));
        randomizeEffect = json_is_true(get("randomizeFX"));
        ranked = json_is_true(get("ranked"));
        const auto *name = json_string_value(get("airwindowSelectedFX"));
        const auto next = awc_find(name);
        if (next == MissingEffect && name)
        {
            std::lock_guard<std::mutex> lock(missingMutex);
            missingName = name;
        }
        select(next, false);
    }
    std::vector<uint32_t> results(const std::string &query = "")
    {
        std::vector<uint32_t> ids(awc_count());
        ids.resize(awc_list(collection, ranked, query.c_str(), ids.data(), ids.size()));
        return ids;
    }
    void jog(int delta)
    {
        if (locked)
            return;
        auto ids = results();
        if (ids.empty())
            return;
        auto pos = std::find(ids.begin(), ids.end(), id.load());
        int i = pos == ids.end() ? (delta < 0 ? 0 : -1) : int(pos - ids.begin());
        select(ids[(i + delta + ids.size()) % ids.size()], true);
    }
};

std::string Parameter::getDisplayValueString()
{
    return text(static_cast<Consolidated *>(module)->id, Display, slot, getValue());
}
void Parameter::setDisplayValueString(std::string s)
{
    auto v = awc_parse(static_cast<Consolidated *>(module)->id, slot, s.c_str());
    if (v >= 0)
        setImmediateValue(v);
}

struct Search : ui::TextField
{
    Consolidated *effect = nullptr;
    void onAction(const ActionEvent &e) override
    {
        auto ids = effect->results(text);
        if (ids.empty() || effect->locked)
            return;
        auto exact = awc_find(text.c_str());
        auto id = std::find(ids.begin(), ids.end(), exact);
        effect->select(id != ids.end() &&
                               string::lowercase(::text(exact, Name)) == string::lowercase(text)
                           ? *id
                           : ids.front(),
                       true);
        if (auto overlay = getAncestorOfType<ui::MenuOverlay>())
            overlay->requestDelete();
        e.consume(this);
    }
};

void addChoices(ui::Menu *menu, Consolidated *fx, const std::vector<uint32_t> &ids)
{
    if (ids.empty())
        menu->addChild(createMenuLabel("No matches"));
    for (auto id : ids)
        menu->addChild(createMenuItem(text(id, Name), CHECKMARK(fx->id == id), [=] {
            if (!fx->locked)
                fx->select(id, true);
        }));
}
void choose(ui::Menu *menu, Consolidated *fx)
{
    auto search = new Search;
    search->effect = fx;
    search->box.size.x = 230;
    search->placeholder = "Find an effect or control";
    menu->addChild(search);
    menu->addChild(createSubmenuItem(
        "Search results", "", [=](ui::Menu *m) { addChoices(m, fx, fx->results(search->text)); }));
    menu->addChild(new ui::MenuSeparator);
    std::map<std::string, std::vector<uint32_t>> groups;
    for (auto id : fx->results())
        groups[text(id, Category)].push_back(id);
    for (auto &[name, ids] : groups)
        menu->addChild(
            createSubmenuItem(name, std::to_string(ids.size()),
                              [fx, group = ids](ui::Menu *m) { addChoices(m, fx, group); }));
}
void more(ui::Menu *menu, Consolidated *fx)
{
    for (unsigned i = Panel; i < awc_params(fx->id); ++i)
    {
        auto slider = new ui::Slider;
        slider->box.size.x = 240;
        slider->quantity = fx->paramQuantities[knob(i)];
        menu->addChild(slider);
    }
}

struct PanelColors
{
    NVGcolor face, rail, ink, soft, accent, cv, rule, well, track, level;
};

const PanelColors &panelColors()
{
    static const PanelColors dark = {
        nvgRGB(33, 29, 36),    nvgRGB(25, 22, 27),    nvgRGB(245, 245, 247), nvgRGB(194, 201, 213),
        nvgRGB(242, 184, 218), nvgRGB(205, 187, 255), nvgRGB(65, 57, 67),    nvgRGB(16, 14, 19),
        nvgRGB(132, 119, 134), nvgRGB(221, 135, 185)};
    static const PanelColors light = {
        nvgRGB(247, 244, 244), nvgRGB(235, 230, 233), nvgRGB(36, 26, 37),    nvgRGB(43, 52, 66),
        nvgRGB(112, 35, 84),   nvgRGB(78, 54, 140),   nvgRGB(209, 200, 206), nvgRGB(255, 255, 255),
        nvgRGB(141, 128, 139), nvgRGB(159, 67, 127)};
    return settings::preferDarkPanels ? dark : light;
}

void fill(NVGcontext *vg, float x, float y, float w, float h, NVGcolor color)
{
    nvgBeginPath(vg);
    nvgRect(vg, x, y, w, h);
    nvgFillColor(vg, color);
    nvgFill(vg);
}
void label(NVGcontext *vg, float x, float y, const std::string &s, float size, NVGcolor color,
           float width)
{
    nvgFontSize(vg, size);
    nvgTextAlign(vg, NVG_ALIGN_CENTER | NVG_ALIGN_MIDDLE);
    nvgFillColor(vg, color);
    float w = nvgTextBounds(vg, 0, 0, s.c_str(), nullptr, nullptr);
    if (w > width)
        nvgFontSize(vg, size * width / w);
    nvgText(vg, x, y, s.c_str(), nullptr);
}

// Rack owns scrolling and the popup. Break the text once at the host's
// actual font metrics, then draw only rows in the visible part of the sheet.
struct Guide : widget::Widget
{
    // Cache the line breaks, then choose the actual colors on each draw.
    using Tone = NVGcolor PanelColors::*;
    struct Row
    {
        std::string text;
        float y, size;
        Tone color;
    };
    unsigned id;
    std::vector<Row> rows;
    explicit Guide(unsigned id) : id(id) { box.size = Vec(394, 350); }

    void layout(NVGcontext *vg)
    {
        float y = 16;
        auto add = [&](std::string value, float size, Tone color) {
            if (value.empty())
                return;
            if (value.compare(0, 2, "# ") == 0)
                value.erase(0, 2);
            nvgFontSize(vg, size);
            const char *start = value.c_str();
            auto end = start + value.size();
            NVGtextRow row;
            while (start < end && nvgTextBreakLines(vg, start, end, box.size.x - 32, &row, 1))
            {
                if (row.next <= start)
                    break;
                if (row.end > row.start)
                    rows.push_back({std::string(row.start, row.end), y, size, color});
                y += row.end == row.start ? 9 : size * 1.35f;
                start = row.next;
            }
            y += 8;
        };
        const auto name = text(id, Name);
        add(name, 21, &PanelColors::ink);
        add(text(id, Summary), 15, &PanelColors::soft);
        const bool offline = name == "DCVoltage" || name == "DitherFloat";
        for (auto section :
             {std::make_pair(offline ? "OFFLINE TEST" : "WHAT TO LISTEN FOR", Notes),
              std::make_pair("AIRWINDOPEDIA BY CHRIS JOHNSON", Article),
              std::make_pair("HOW IT WORKS", SignalPath)})
        {
            auto body = text(id, section.second);
            if (body.empty())
                continue;
            y += 10;
            add(section.first, 12, &PanelColors::accent);
            add(body, 15, &PanelColors::ink);
        }
        box.size.y = std::max(box.size.y, y + 8);
    }

    void draw(const DrawArgs &args) override { paint(args, APP->window->uiFont->handle); }
    void paint(const DrawArgs &args, int font)
    {
        auto vg = args.vg;
        nvgSave(vg);
        nvgFontFaceId(vg, font);
        nvgTextAlign(vg, NVG_ALIGN_LEFT | NVG_ALIGN_TOP);
        if (rows.empty())
            layout(vg);
        const auto &colors = panelColors();
        fill(vg, 0, 0, box.size.x, box.size.y, colors.face);
        for (const auto &line : rows)
        {
            if (line.y > args.clipBox.pos.y + args.clipBox.size.y)
                break;
            if (line.y + line.size * 1.35f < args.clipBox.pos.y)
                continue;
            nvgFontSize(vg, line.size);
            nvgFillColor(vg, colors.*line.color);
            nvgText(vg, 16, line.y, line.text.c_str(), nullptr);
        }
        nvgRestore(vg);
    }
};

void guide(ui::Menu *menu, unsigned id)
{
    auto scroll = new ui::ScrollWidget;
    scroll->box.size = Vec(410, 350);
    scroll->container->addChild(new Guide(id));
    menu->addChild(scroll);
}

struct Dial : app::Knob
{
    bool depth = false;
    Dial()
    {
        box.size = Vec(30, 30);
        minAngle = -2.43f;
        maxAngle = 2.43f;
    }
    void draw(const DrawArgs &args) override
    {
        const auto &colors = panelColors();
        auto vg = args.vg;
        float r = box.size.x / 2;
        auto q = getParamQuantity();
        float v = q ? q->getScaledValue() : 0.5f;
        float angle = minAngle + v * (maxAngle - minAngle);
        nvgSave(vg);
        nvgTranslate(vg, r, r);
        nvgBeginPath(vg);
        nvgCircle(vg, 0, 0, r - 2);
        nvgFillColor(vg, colors.well);
        nvgFill(vg);
        auto arc = [&](float from, float to, NVGcolor color) {
            nvgBeginPath(vg);
            nvgArc(vg, 0, 0, r - 1, from - M_PI_2, to - M_PI_2, NVG_CW);
            nvgStrokeColor(vg, color);
            nvgStrokeWidth(vg, 2);
            nvgStroke(vg);
        };
        arc(minAngle, maxAngle, colors.track);
        float start = depth ? 0 : minAngle;
        if (std::abs(angle - start) > .001f)
            arc(std::min(start, angle), std::max(start, angle), depth ? colors.cv : colors.level);
        nvgRotate(vg, angle);
        fill(vg, -1, 3 - r, 2, r * 0.52f, colors.ink);
        nvgRestore(vg);
    }
};

struct Face : app::ModuleWidget
{
    static constexpr int Width = 24 * 15;
    Dial *controls[Panel]{}, *scales[Panel]{};
    Consolidated *fx;
    explicit Face(Consolidated *m) : fx(m)
    {
        setModule(m);
        box.size = Vec(Width, RACK_GRID_HEIGHT);
        for (unsigned i = 0; i < Panel; ++i)
        {
            float x = Width / 2 * (i / 5);
            float y = 98 + 47 * (i % 5);
            controls[i] = createParamCentered<Dial>(Vec(x + 23, y), m, knob(i));
            addParam(controls[i]);
            scales[i] = createParam<Dial>(Vec(x + 115, y - 10), m, Depth + i);
            scales[i]->depth = true;
            scales[i]->box.size = Vec(20, 20);
            addParam(scales[i]);
            addInput(createInputCentered<DarkPJ301MPort>(Vec(x + 155, y), m, 2 + i));
        }
        for (int ch = 0; ch < 2; ++ch)
        {
            addInput(createInputCentered<DarkPJ301MPort>(Vec(32 + 40 * ch, 352), m, ch));
            addOutput(createOutputCentered<DarkPJ301MPort>(Vec(Width - 72 + 40 * ch, 352), m, ch));
            addParam(createParamCentered<Dial>(Vec(126 + 108 * ch, 352), m, InputTrim + ch));
        }
    }
    void step() override
    {
        auto count = awc_params(fx ? fx->id.load() : awc_find("Galactic"));
        for (unsigned i = 0; i < Panel; ++i)
        {
            controls[i]->visible = i < count;
            scales[i]->visible = i < count;
        }
        app::ModuleWidget::step();
    }
    void draw(const DrawArgs &args) override
    {
        const auto &colors = panelColors();
        auto vg = args.vg;
        unsigned id = fx ? fx->id.load() : awc_find("Galactic");
        nvgSave(vg);
        nvgFontFaceId(vg, APP->window->uiFont->handle);
        fill(vg, 0, 0, Width, box.size.y, colors.face);
        fill(vg, 0, 0, Width, 70, colors.rail);
        label(vg, 66, 15, "Consolidated", 13, colors.soft, 108);
        label(vg, 250, 15, id == MissingEffect ? "Unavailable" : text(id, Category), 12,
              colors.soft, 91);
        if (id != MissingEffect)
            label(vg, 327, 15, "Guide", 13, colors.cv, 46);
        fill(vg, 12, 29, Width - 24, 1, colors.rule);
        const auto title = fx && id == MissingEffect ? fx->selectedName()
                           : fx && !fx->ready         ? "Set Rack to 44.1–192 kHz"
                                                     : text(id, Name);
        label(vg, Width / 2, 49, title, 23, colors.ink, 246);
        if (!fx || !fx->locked)
        {
            label(vg, 25, 49, "‹", 26, colors.accent, 20);
            label(vg, Width - 25, 49, "›", 26, colors.accent, 20);
        }
        else
            label(vg, Width - 29, 49, "Lock", 11, colors.accent, 38);
        fill(vg, Width / 2, 78, 1, 224, colors.rule);
        for (unsigned i = 0; i < Panel; ++i)
        {
            int x = Width / 2 * (i / 5), y = 98 + 47 * (i % 5);
            if (i % 5 != 4)
                fill(vg, x + 10, y + 23, Width / 2 - 20, 1, colors.rule);
            if (i >= awc_params(id))
            {
                label(vg, x + 77, y, "—", 15, colors.track, 64);
                continue;
            }
            float v = fx ? fx->params[knob(i)].getValue() : awc_default(id, i);
            label(vg, x + 77, y - 8, text(id, Label, i), 13, colors.ink, 70);
            label(vg, x + 77, y + 8, text(id, Display, i, v), 11, colors.cv, 70);
        }
        fill(vg, 12, 309, Width - 24, 1, colors.rule);
        label(vg, 52, 324, "IN    L / R", 11, colors.soft, 72);
        label(vg, Width - 52, 324, "OUT    L / R", 11, colors.soft, 80);
        label(vg, 126, 324, "INPUT", 10, colors.soft, 55);
        label(vg, 234, 324, "OUTPUT", 10, colors.soft, 55);
        label(vg, 180, 352,
              awc_params(id) > Panel ? "+" + std::to_string(awc_params(id) - Panel) + " more"
                                     : "5 V",
              12, colors.accent, 62);
        nvgRestore(vg);
        app::ModuleWidget::draw(args);
    }
    void onButton(const ButtonEvent &e) override
    {
        if (fx && e.button == GLFW_MOUSE_BUTTON_LEFT && e.action == GLFW_PRESS)
        {
            if (e.pos.y <= 29 && e.pos.x >= 300 && fx->id != MissingEffect)
            {
                guide(createMenu(), fx->id);
                e.consume(this);
                return;
            }
            if (e.pos.y > 29 && e.pos.y < 70 && !fx->locked)
            {
                if (e.pos.x < 45)
                    fx->jog(-1);
                else if (e.pos.x > Width - 45)
                    fx->jog(1);
                else
                    choose(createMenu(), fx);
                e.consume(this);
                return;
            }
            if (e.pos.y >= 333 && std::abs(e.pos.x - 180) < 31 && awc_params(fx->id) > Panel)
            {
                more(createMenu(), fx);
                e.consume(this);
                return;
            }
        }
        app::ModuleWidget::onButton(e);
    }
    void appendContextMenu(ui::Menu *menu) override
    {
        auto m = fx;
        if (!m)
            return;
        menu->addChild(new ui::MenuSeparator);
        menu->addChild(createMenuLabel(m->selectedName()));
        if (m->id != MissingEffect)
            menu->addChild(createSubmenuItem("Guide", "", [id = m->id.load()](ui::Menu *sub) {
                guide(sub, id);
            }));
        menu->addChild(createSubmenuItem(
            "Choose effect", "", [m](ui::Menu *sub) { choose(sub, m); }, m->locked));
        if (awc_params(m->id) > Panel)
            menu->addChild(
                createSubmenuItem("More controls", "", [m](ui::Menu *sub) { more(sub, m); }));
        menu->addChild(createIndexSubmenuItem(
            "Collection", {"All effects", "Recommended", "Basic", "Latest", "Console desks"},
            [m] { return m->collection.load(); }, [m](size_t c) { m->collection = c; }));
        menu->addChild(createBoolMenuItem(
            "Chris’s order", "", [m] { return m->ranked.load(); }, [m](bool v) { m->ranked = v; }));
        menu->addChild(createBoolMenuItem(
            "Lock effect", "", [m] { return m->locked.load(); }, [m](bool v) { m->locked = v; }));
        menu->addChild(createBoolMenuItem(
            "Include effect when randomizing", "", [m] { return m->randomizeEffect.load(); },
            [m](bool v) { m->randomizeEffect = v; }));
        menu->addChild(new ui::MenuSeparator);
        menu->addChild(createIndexSubmenuItem(
            "Routing",
            {"Sum to stereo", "Polyphonic", "MixMaster", "MixMaster to stereo sum",
             "MixMaster to polyphonic", "Polyphonic to MixMaster"},
            [m] { return m->mode.load(); },
            [m](size_t index) {
                m->mode = index;
                m->prepare();
            }));
        menu->addChild(createIndexSubmenuItem(
            "Block size", {"4", "8", "16", "32", "64"},
            [m] { return size_t(std::log2(m->size.load())) - 2; },
            [m](size_t index) {
                m->size = 4 << index;
                m->prepare();
            }));
        menu->addChild(createMenuItem("Clear effect history", "", [m] { m->prepare(); }));
    }
};
} // namespace
void init(Plugin *plugin) { plugin->addModel(createModel<Consolidated, Face>("Consolidated")); }
