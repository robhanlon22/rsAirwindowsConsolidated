// Exercise the private guide renderer without adding entry points to the plug-in.
// Supply a local TrueType font and output path. No Rack installation is required.
#ifdef NDEBUG
#undef NDEBUG
#endif
#include "../rack/src/bridge.cpp"
#include <stb_image_write.h>
#include <cassert>
#include <cstdio>

int main(int argc, char **argv)
{
    assert(argc >= 3);
    assert(glfwInit());
    glfwWindowHint(GLFW_VISIBLE, GLFW_FALSE);
    glfwWindowHint(GLFW_STENCIL_BITS, 8);
    GLFWwindow *win = glfwCreateWindow(788, 700, "Guide test", nullptr, nullptr);
    assert(win);
    glfwMakeContextCurrent(win);
    assert(glewInit() == GLEW_OK);
    auto vg = nvgCreateGL2(NVG_ANTIALIAS | NVG_STENCIL_STROKES);
    assert(vg);
    int font = nvgCreateFont(vg, "ui", argv[1]);
    assert(font >= 0);
    glViewport(0, 0, 788, 700);
    glClear(GL_COLOR_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
    nvgBeginFrame(vg, 394, 350, 2);
    nvgFontFaceId(vg, font);
    nvgTextAlign(vg, NVG_ALIGN_TOP | NVG_ALIGN_LEFT);
    int lines = 0;
    float widest = 0;
    for (unsigned id = 0; id < awc_count(); ++id)
    {
        Guide test(id);
        test.layout(vg);
        assert(test.rows.size() >= 4);
        assert(test.rows.front().text == text(id, Name));
        assert(test.rows.back().y > 0);
        auto heading = [&](const char *title) {
            return std::find_if(test.rows.begin(), test.rows.end(),
                                [&](const auto &row) { return row.text == title; });
        };
        const auto path = heading("HOW IT WORKS");
        const auto article = heading("AIRWINDOPEDIA BY CHRIS JOHNSON");
        assert(path != test.rows.end());
        assert(text(id, Article).empty() ? article == test.rows.end() : article < path);
        float y = 0;
        for (auto &r : test.rows)
        {
            ++lines;
            assert(r.y >= y && r.y + r.size < test.box.size.y);
            y = r.y + r.size;
            nvgFontSize(vg, r.size);
            float w = nvgTextBounds(vg, 0, 0, r.text.c_str(), nullptr, nullptr);
            if (w > widest)
                widest = w;
            assert(w < test.box.size.x - 16);
        }
    }
    Guide galactic(awc_find("Galactic"));
    widget::Widget::DrawArgs args;
    args.vg = vg;
    args.clipBox = math::Rect(math::Vec(), math::Vec(394, 350));
    settings::preferDarkPanels = true;
    galactic.paint(args, font);
    nvgEndFrame(vg);
    std::vector<unsigned char> data(788 * 700 * 4);
    glReadPixels(0, 0, 788, 700, GL_RGBA, GL_UNSIGNED_BYTE, data.data());
    assert(stbi_write_png(argv[2], 788, 700, 4, data.data() + 788 * 699 * 4, -788 * 4));
    assert(data[0] < 64);
    const auto *rows = galactic.rows.data();
    settings::preferDarkPanels = false;
    glClear(GL_COLOR_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
    nvgBeginFrame(vg, 394, 350, 2);
    galactic.paint(args, font);
    nvgEndFrame(vg);
    assert(rows == galactic.rows.data());
    glReadPixels(0, 0, 788, 700, GL_RGBA, GL_UNSIGNED_BYTE, data.data());
    assert(data[0] > 210);
    auto path = std::string(argv[2]) + ".light.png";
    assert(stbi_write_png(path.c_str(), 788, 700, 4, data.data() + 788 * 699 * 4, -788 * 4));
    nvgDeleteGL2(vg);
    glfwDestroyWindow(win);
    glfwTerminate();
    printf("%u guides. %d rows. Max width %.1f.\n", awc_count(), lines, widest);
}
