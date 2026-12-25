# TypoForge

**纯 Rust 实现的高性能中文学术 Word（OOXML `.docx`）排版与质检 CLI**，内置零外部依赖的递归下降 **LaTeX → 原生 Word OMML（`<m:oMath>`）** 数学公式编译器。

[English README](./README_EN.md) · [基准测试规范](./benchmarks/TASK_SPEC.md) · [示例论文源稿](./examples/thesis/benchmark_thesis.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![OOXML Audit](https://img.shields.io/badge/OOXML%20Audit-100%2F100-brightgreen.svg)](./benchmarks/TASK_SPEC.md)

---

## 为什么做 TypoForge？

传统 Python（`python-docx` / `pandoc` / COM 自动化）在中文学术论文与技术报告的 Word 排版中普遍存在三个痛点：

1. **启动与批处理慢**：Python 运行时冷启动动辄 500ms+，批量渲染数十份报告耗时十几秒且内存占用过百 MB。
2. **原生数学公式缺失**：`python-docx` 没有原生 Word OMML（`<m:oMath>`）接口，要么退化成丑陋的斜体字符，要么额外串联 LaTeX/MathML/XSLT 脆弱流水线。
3. **OOXML 细节频繁翻车**：中英文字体分离（`w:eastAsia` / `w:ascii`）、国标 2 字符缩进（`firstLineChars="200"`）、固定行距裁切公式或插图、三节罗马/阿拉伯独立页码、原生 `footnotes.xml` 页底脚注与代码块跨页断行等问题反复返工。

**TypoForge** 直接用纯 Rust（仅依赖纯 Rust `zip` crate）将 Markdown 编译为严格合规的 OOXML `.docx`：**单个 ~770 KB 零依赖可执行文件、14 ms 冷启动、128 篇/秒批量吞吐、原生可编辑 Word 数学公式与矩阵**。

---

## 核心特性

- **纯 Rust LaTeX → Word 原生 OMML 编译器**（`src/omml.rs`）
  - 支持行内公式 `$...$` 与独立编号公式 `$$ ... \tag{1-1} $$`
  - 原生生成可双击编辑的 `<m:oMath>`：多层分式（`<m:f>`）、根号（`<m:rad>`）、求和/积分上下限（`<m:nary>`）、自适应伸缩括号（`<m:d>`）、重音/矢量顶标（`<m:acc>`）、上下标与 **2D 矩阵（`<m:m>`）**
  - 独立公式自动采用 3 列无边框布局精确居中、编号严格贴右边距，并自动解除固定行距避免公式上下裁切
- **国标中文学术版式开箱即用**（`src/docx_writer.rs`）
  - **三节分页结构**：封面节（无页眉页脚）→ 中英文摘要与自动 TOC 目录节（罗马页码 `I, II, III`）→ 正文与参考文献节（带下划线页眉、阿拉伯页码从 `1` 重新计数），零多余空白页
  - **严格中英字体分离**：每个 run 显式写入 `w:eastAsia`（宋体/黑体）与 `w:ascii` / `w:hAnsi`（Times New Roman）
  - **学术三线表**：1.5pt 顶/底线、0.75pt 表头底线、零竖线、`tblHeader` 跨页重复表头、`cantSplit` 行不断页
  - **高清插图与防分离**：读取 PNG 真实尺寸按版心宽度等比缩放，`keepNext` 绑定图注
  - **完整不断页代码块**：Consolas 等宽、柔和灰底与细边框，封装于 `cantSplit` 容器避免代码跨页腰斩
  - **原生页底脚注 & 参考文献悬挂缩进**：生成真实 `word/footnotes.xml` 脚注与 GB/T 7714 2 字符悬挂缩进
- **4 ms 极速 OOXML 体检器**（`src/audit.rs`）
  - 内置 12 项 / 100 分 OOXML 规范自动化审计，支持 `--json` 输出，可直接接入 CI 或 AI Agent 闭环质检

---

## 实测对比：Rust `typoforge` vs Python `python-docx`

测试文档为 [examples/thesis/benchmark_thesis.md](./examples/thesis/benchmark_thesis.md)（6 章、11 个编号公式 + 14+ 行内公式含矩阵/积分、6 张三线表、4 张 220 DPI 插图、2 段代码、4 处脚注、15 条参考文献），验收标准见 [benchmarks/TASK_SPEC.md](./benchmarks/TASK_SPEC.md)。

| 指标 | Rust `typoforge` | Python `python-docx` | 对比差距 |
| :--- | :---: | :---: | :---: |
| **单篇冷启动耗时**（5 次中位数） | **14.38 ms** | 506.51 ms | **快 35.2×** |
| **内核构建耗时**（进程内中位数） | **8.16 ms** | 237.24 ms | **快 29.1×** |
| **50 篇连续批量吞吐** | **387.8 ms（128.9 篇/秒）** | 11,804.2 ms（4.2 篇/秒） | **快 30.4×** |
| **批量峰值内存（RSS）** | **6.28 MB** | 119.51 MB | **省内存 19.0×** |
| **交付体量** | **~770 KB 单文件二进制** | Python + `python-docx` + `lxml` + `Pillow` | 零外部依赖 |
| **12 项 OOXML 规范得分** | **100 / 100** | 76 / 100 | **+24 分** |
| **原生 `<m:oMath>` 公式数** | **66 个**（含 4 处矩阵） | 0 个 | 原生可编辑 vs 文本回退 |
| **原生页底脚注 (`footnotes.xml`)** | **4 / 4** | 0（回退为文末附注） | 原生支持 |
| **真实 Word 渲染总页数 / 空白页** | **20 页 / 0 空白页** | 21 页 / 0 空白页（目录溢出） | 更紧凑 |

### 真实 Microsoft Word 渲染视觉对比

以下截图均由 Microsoft Word 打开 `.docx`、刷新目录域并导出 PDF 后逐页渲染生成：

#### 1. 矩阵公式、长公式单行排布与代码块对比
![Matrix and Code Comparison](./docs/images/compare_05_ch3_matrix_code.png)

#### 2. 高清插图、增量容量公式、原生页底脚注与代码块不断页保护
![Figure, OMML, Footnote Comparison](./docs/images/compare_04_fig_math.png)

#### 3. 积分/分式公式与右对齐编号
![Chapter 1 Math Comparison](./docs/images/compare_03_ch1_math.png)

#### 4. 自动目录收敛度（单页收口 vs 溢出）
![TOC Comparison](./docs/images/compare_02_toc.png)

> **工程边界说明**：TypoForge 将 `.docx` 生成压缩至 **7–8 ms** 并消除格式缺陷；若后续流程需要调用 Microsoft Word 或 LibreOffice 渲染分页并导出 PDF，该导出步骤的耗时仍由办公软件自身引擎决定（实测 Word 导出含 66 个 OMML 公式的 20 页论文约耗时 8 秒）。

---

## 快速开始

### 方式一：直接下载预编译二进制

前往 [Releases](https://github.com/YYK-beep/typoforge/releases) 下载对应平台的单文件二进制（Windows 直接下载 `typoforge.exe`），放入 `PATH` 即可使用。

### 方式二：从源码编译安装

需要 Rust 工具链（`edition = 2021`）：

```bash
git clone https://github.com/YYK-beep/typoforge.git
cd typoforge
cargo build --release
# 或者安装到 Cargo bin 目录
cargo install --path .
```

### 常用命令

```bash
# 1. 编译单篇 Markdown 为国标学术 Word (.docx)
typoforge build examples/thesis/benchmark_thesis.md -o thesis.docx

# 2. 批量生成压测 / 批量套版
typoforge batch examples/thesis/benchmark_thesis.md -o ./batch_out -n 50

# 3. 4ms 极速 OOXML 12 项规范质检（支持 --json 供脚本或 AI Agent 解析）
typoforge audit thesis.docx
typoforge audit thesis.docx --json
```

### 复现 Rust vs Python 基准测试

```bash
cargo build --release
pip install python-docx
python benchmarks/run_benchmark.py
```

---

## 项目结构

```text
typoforge/
├── src/
│   ├── lib.rs             # 库导出入口
│   ├── main.rs            # CLI 入口（build / batch / audit）
│   ├── parser.rs          # Markdown + YAML Frontmatter + 公式/表格/脚注解析器
│   ├── omml.rs            # 纯 Rust 递归下降 LaTeX → Word OMML (<m:oMath>) 编译器
│   ├── docx_writer.rs     # 零外部模板依赖的 OOXML (.docx) 打包写入器
│   └── audit.rs           # 12 项 OOXML 合规性自动化质检器
├── tests/
│   └── integration_test.rs
├── examples/
│   └── thesis/            # 完整示例论文源稿 + 4 张 220 DPI 科研插图
├── benchmarks/            # 验收规范、python-docx 对照基线与一键压测脚本
└── docs/images/           # 真实 Microsoft Word 渲染对比截图
```

---

## 路线图

- [ ] 支持通过 YAML/TOML 配置文件自定义各高校论文模板（封面、字体、行距、页眉与编号风格）
- [ ] 支持更多 LaTeX 环境（`cases` 分段函数、`aligned` 多行对齐公式、`\mathbb` / `\mathcal` 完整映射）
- [ ] 支持 JPEG / SVG 插图自动解析尺寸嵌入
- [ ] 提供 JSON AST 输入模式，方便与 LLM / 科研写作 Agent 无缝集成

## License

本项目基于 [MIT License](./LICENSE) 开源。
