---
title: 基于时序联合嵌入预测架构的动力电池健康状态跨域估计研究
subtitle: 硕士学位论文标准化排版压测基准文档（TypoForge Benchmark v1.0）
author: 林致远
student_id: "2024120088"
school: 机械与车辆工程学院
major: 车辆工程（新能源汽车方向）
advisor: 张明远 教授
date: 2026年12月
header_text: 动力电池健康状态跨域估计研究
abstract_zh: |
  针对新能源汽车动力电池在跨化学体系、跨温度工况与随机充电片段场景下健康状态（State of Health, SOH）估计精度骤降、小样本迁移能力不足等核心问题，本文构建了融合电化学机理约束与自监督预训练的时序联合嵌入预测架构（Time-Series Joint Embedding Predictive Architecture, TS-JEPA）。首先，系统梳理了涵盖 BatteryLife 16 组完整循环数据集与 ReLiB_100k 随机充电片段的多源异构基准数据，提出统一的容量衰减口径归一化与增量容量（IC/DV）平滑滤波框架。其次，在隐空间中引入多尺度掩码预测目标与指数移动平均（EMA）目标编码器，避免了像素级重构对高频采样噪声的过拟合。实验结果表明，在 5 折跨电池组交叉验证下，所提方法在 LFP、NCM 与 NCA 三类体系上的平均均方根误差（RMSE）降至 0.94%，较强基线 PatchTST 与 iTransformer 分别降低了 33.8% 与 30.4%；在 CALB 至 RWTH 跨实验室零样本微调任务中，仅使用 5% 目标域标注电芯即可将误差控制在 1.38% 以内。
keywords_zh: 动力电池；健康状态估计；自监督预训练；联合嵌入预测架构；跨域泛化
abstract_en: |
  Accurate State of Health (SOH) estimation for lithium-ion power batteries under cross-chemistry, cross-temperature, and partial random-charging conditions remains a critical bottleneck for electric vehicle fleet management. Existing supervised deep learning pipelines suffer from severe performance degradation when transferred across laboratories or battery chemistries due to distribution shifts and scarce end-of-life labels. To address this challenge, we propose a Time-Series Joint Embedding Predictive Architecture (TS-JEPA) that performs masked latent-space prediction over multi-channel voltage, current, and temperature trajectories rather than raw signal reconstruction. Comprehensive evaluations across 16 BatteryLife cycling cohorts and real-world EV charging records demonstrate that TS-JEPA achieves an average 5-fold cross-validation RMSE of 0.94%, outperforming PatchTST and iTransformer by 33.8% and 30.4%, respectively, while maintaining strong zero-shot and few-shot transferability across heterogeneous battery chemistries.
keywords_en: Lithium-ion Battery; State of Health; Self-Supervised Learning; TS-JEPA; Domain Generalization
---

# 第1章 绪论

## 1.1 研究背景与意义

随着全球交通领域碳中和进程的加速推进，电动汽车渗透率持续攀升，动力电池作为整车成本占比最高且安全敏感度最强的核心部件，其全生命周期状态监测与衰减预测已成为行业焦点[^1]。在实际车载运行环境中，锂离子电池长期经受剧烈的环境温度波动、不规则快充倍率冲击与复杂道路载荷谱激励，内部活性锂损失（Loss of Lithium Inventory, LLI）与正负极活性物质退化（Loss of Active Material, LAM）相互耦合，导致可用容量衰减与内阻非线性增长。

工程上通常采用健康状态 $\text{SOH}$ 来量化电池当前老化程度。设第 $k$ 个充放电循环测得的可用放电容量为 $Q_k$，电芯出厂标称额定容量为 $C_{\text{nom}}$，则容量口径下的健康状态定义为式 (1-1)：

$$
\text{SOH}_k = \frac{Q_k}{C_{\text{nom}}} \times 100\% \tag{1-1}
$$

对于非完整充放电片段（如真实车端 30%–80% SOC 充电区间），直接获取满放容量并不可行，需要依据安时积分与荷电状态增量 $\Delta \text{SOC}_k = \text{SOC}_{\text{end}} - \text{SOC}_{\text{start}}$ 进行等价折算，如式 (1-2) 所示：

$$
\widehat{Q}_k = \frac{1}{\Delta \text{SOC}_k} \int_{t_0}^{t_1} \eta(T) \cdot I(t)\,dt \tag{1-2}
$$

其中 $\eta(T)$ 为温度相关的库仑效率因子，$I(t)$ 为采样时刻 $t$ 的充电电流。当电池 $\text{SOH}_k$ 衰减至 80% 以下时，一般认为动力电池达到车用寿终阈值（End of Life, EOL），需及时触发梯次利用或退役预警。

## 1.2 国内外研究现状

现有电池健康状态估计方法大致可分为三大技术路线：基于物理电化学机理的模型驱动方法、基于等效电路与滤波辨识的混合方法，以及基于深度学习的数据驱动方法。表 1-1 总结了三类主流方法在精度、可解释性与跨域部署成本上的核心差异。

| 方法类别 | 代表模型 | 典型精度（RMSE） | 跨域泛化能力 | 车端算力需求 | 主要局限 |
| --- | --- | --- | --- | --- | --- |
| 电化学机理模型 | P2D / SPM / SPMe | 1.2%–2.5% | 高（物理一致） | 高（偏微分求解） | 参数辨识困难，老化耦合复杂 |
| 等效电路滤波法 | 2RC + EKF / UKF | 1.5%–3.0% | 中（需在线辨识） | 极低（MCU 可跑） | 对剧烈温变与滞回效应敏感 |
| 传统机器学习 | GPR / XGBoost / SVR | 1.8%–2.8% | 低（依赖手工特征） | 低 | 换车型或换充电协议后特征失效 |
| 监督深度学习 | BiLSTM / PatchTST | 1.1%–1.9% | 中低（需大量标签） | 中（GPU/NPU） | 小样本故障与新化学体系过拟合 |
| 自监督基础模型 | TS-JEPA（本文） | 0.8%–1.1% | 高（隐空间对齐） | 中（可蒸馏部署） | 预训练阶段需多源异构数据治理 |
Table: 表 1-1 动力电池健康状态主流估计方法综合对比

### 1.2.1 传统特征工程与浅层学习

早期研究依赖恒流充电时间、恒压阶段电流衰减斜率、增量容量曲线（IC 曲线，即 $dQ/dV$）峰值位置与峰高等手工健康因子（Health Indicators, HIs）。通过皮尔逊相关系数 $\rho_{X,Y}$ 筛选与容量强相关的退化指标：

$$
\rho_{X,Y} = \frac{\sum_{i=1}^{N} (x_i - \bar{x})(y_i - \bar{y})}{\sqrt{\sum_{i=1}^{N}(x_i - \bar{x})^2} \sqrt{\sum_{i=1}^{N}(y_i - \bar{y})^2}} \tag{1-3}
$$

然而，在真实车端场景下，车主极少从 0% 充至 100%，往往缺失完整的恒流-恒压转换段，导致传统手工健康因子大面积缺失或畸变[^2]。

### 1.2.2 深度时序模型与自监督预训练

近年来，基于自注意力机制的 Transformer 变体（如 PatchTST、iTransformer）显著提升了长序列建模能力。但在电池领域，高质量寿终标注电芯的测试周期往往长达 6–18 个月，标注成本极其高昂。相较于逐点重构原始波形的掩码自编码器（MAE），联合嵌入预测架构（JEPA）仅在抽象表征空间内预测被掩码区间的语义向量，从机制上剔除了传感器高频白噪声的干扰。

## 1.3 本文主要研究内容与章节安排

本文围绕“多源异构数据治理—隐空间自监督预训练—跨域小样本迁移—车端轻量化部署”四个递进环节展开研究。第 2 章建立多源电池基准数据治理口径；第 3 章详细推导 TS-JEPA 网络结构与损失函数；第 4 章开展 5 折交叉验证、消融实验与跨实验室迁移评测；第 5 章验证端侧量化推理延迟与鲁棒性；第 6 章总结全文并展望后续研究方向。

# 第2章 多源异构电池数据治理与特征分析

## 2.1 实验数据集全景与统一口径

为全面评估模型在跨电芯体系（LFP / NCM / NCA / Na-ion）、跨倍率与跨温度下的真实泛化能力，本文汇总了开源 BatteryLife 基准中的核心循环子集与真实电动车随机片段数据集，如表 2-1 所示。

| 数据集名称 | 正极体系 | 标称容量 (Ah) | 电芯数量 | 测试温度 (°C) | 数据形态 |
| --- | --- | --- | --- | --- | --- |
| CALB | LFP | 58.0 | 56 | 0 / 25 / 35 / 45 | 工业大容量完整循环 |
| MATR | LFP | 1.1 | 180 | 30 | 多步快充完整循环 |
| RWTH | NCM | 1.85 | 48 | 25 | 标准化老化测试 |
| SNL | LFP / NCM / NCA | 1.1–3.2 | 61 | 15 / 25 / 35 | 多体系多温区对比 |
| XJTU | NCM | 2.0 | 55 | 25 | 多工况随机放电 |
| ReLiB_100k | 混合车端 | 40–180 | 1000+ | -10–45 | 非完整随机充电片段 |
Table: 表 2-1 多源动力电池健康状态基准数据集统计摘要

如图 2-1 所示，不同化学体系与温度条件下的电池容量衰减呈现出显著的非线性分化特征。其中，高温高倍率循环的 LFP-02 电芯在第 600 次循环附近即出现明显的“跳水拐点”（Knee Point），而常温 LFP-01 电芯直至第 850 次循环后才开始加速衰减。

![图 2-1 多化学体系锂电池容量衰减轨迹对比](assets/fig1_soh_curves.png)

## 2.2 充电曲线重采样与增量容量滤波

原始车载与实验室采样序列存在采样频率不均（0.1 Hz 至 10 Hz 不等）及量测毛刺问题。对于任意一次充电片段 $\mathcal{S} = \{(V_i, I_i, T_i, t_i)\}_{i=1}^{L}$，我们首先沿统一电压网格 $V \in [V_{\min}, V_{\max}]$ 执行分段三次埃尔米特插值（PCHIP），确保容量-电压单调性不被破坏；随后采用 Savitzky-Golay 卷积平滑滤波器抑制微分放大效应，得到增量容量特征序列：

$$
\text{IC}(V_j) = \frac{\partial Q}{\partial V}\bigg|_{V=V_j} \approx \frac{\sum_{m=-M}^{M} c_m Q(V_{j+m})}{\Delta V} \tag{2-1}
$$

对于输入特征矩阵 $\mathbf{X} \in \mathbb{R}^{C \times L}$（包含电压 $V$、电流 $I$、温度 $T$ 与累计充入电量 $q$ 四个通道），采用分通道稳健标准化以消除跨电芯容量量级差异：

$$
\tilde{x}_{c,t} = \frac{x_{c,t} - \mu_c}{\sigma_c + \varepsilon}, \quad \varepsilon = 10^{-6} \tag{2-2}
$$

## 2.3 严格防泄漏的分组划分协议

电池领域最常见的数据泄漏陷阱在于将同一颗电芯的不同循环随机切分至训练集与测试集，导致模型仅靠“背诵电芯个体指纹”即可获得虚高的测试精度[^3]。本文严格遵循 **Cell-Level 5-Fold 分层分组交叉验证** 协议，确保任意一颗电芯的全部循环记录严格归属于同一折中，预处理核心流程如代码清单 2-1 所示。

```python
def group_stratified_split(cell_records, n_splits=5, seed=42):
    """按电芯ID严格分组并按化学体系分层切分，杜绝跨折数据泄漏"""
    rng = np.random.default_rng(seed)
    by_chem = defaultdict(list)
    for rec in cell_records:
        by_chem[rec.chemistry].append(rec.cell_id)
    folds = [[] for _ in range(n_splits)]
    for chem, ids in by_chem.items():
        uniq = sorted(set(ids))
        rng.shuffle(uniq)
        for idx, cid in enumerate(uniq):
            folds[idx % n_splits].append(cid)
    return folds
```

# 第3章 TS-JEPA 时序联合嵌入预测架构设计

## 3.1 总体架构与多尺度分块嵌入

给定标准化后的充电片段张量 $\mathbf{X} \in \mathbb{R}^{C \times L}$，首先沿时间轴将其切分为长度为 $P$、步长为 $S$ 的重叠时序切片（Patches），切片总数 $N = \lfloor (L - P)/S \rfloor + 1$。每个切片经线性投影层与可学习位置编码 $\mathbf{E}_{\text{pos}}$ 映射为 $D$ 维词元（Token）序列：

$$
\mathbf{Z}_0 = \text{PatchEmbed}(\mathbf{X}) + \mathbf{E}_{\text{pos}} \in \mathbb{R}^{N \times D} \tag{3-1}
$$

在编码器内部，采用多头自注意力机制捕获电压平台拐点与温升斜率之间的长程耦合关系：

$$
\text{Attention}(\mathbf{Q}, \mathbf{K}, \mathbf{V}) = \text{softmax}\left(\frac{\mathbf{Q}\mathbf{K}^{\top}}{\sqrt{d_k}}\right)\mathbf{V} \tag{3-2}
$$

其中查询矩阵 $\mathbf{Q} = \mathbf{Z}\mathbf{W}_Q$、键矩阵 $\mathbf{K} = \mathbf{Z}\mathbf{W}_K$、值矩阵 $\mathbf{V} = \mathbf{Z}\mathbf{W}_V$，缩放因子 $\sqrt{d_k}$ 用于防止深层梯度饱和。表 3-1 给出了 TS-JEPA 预训练与下游微调阶段的关键超参数配置。

| 模块 / 超参数 | 配置取值 | 设计依据 |
| --- | --- | --- |
| 切片长度 $P$ / 步长 $S$ | 16 / 8 | 覆盖完整电压微平台同时保留边界连续性 |
| 编码器隐层维度 $D$ | 256 | 兼顾表征容量与小样本防过拟合 |
| Transformer 层数 / 头数 | 6 层 / 8 头 | 平衡跨通道耦合深度与推理延迟 |
| 目标块掩码比例 | 45%（4 个连续块） | 迫使预测器推理全局衰减趋势而非局部插值 |
| EMA 动量系数 $\tau$ | 0.996 → 1.000 | 余弦退火平滑更新目标编码器，防止表征坍塌 |
| 优化器与学习率 | AdamW ($3 \times 10^{-4}$) | 配合 Cosine 预热策略稳定收敛 |
Table: 表 3-1 TS-JEPA 模型核心架构与训练超参数设置

## 3.2 隐空间掩码预测与防坍塌机制

与像素级重构不同，TS-JEPA 包含上下文编码器 $f_\theta$、轻量预测器 $g_\phi$ 以及无梯度目标编码器 $f_{\bar{\theta}}$。上下文编码器仅接收未被掩码的上下文集合 $\mathcal{M}_c$，预测器结合目标位置掩码词元 $\mathbf{m}_j$ 预测被遮挡目标块 $\mathcal{M}_t$ 在隐空间中的表征 $\hat{\mathbf{s}}_j = g_\phi(f_\theta(\mathbf{Z}_{\mathcal{M}_c}), \mathbf{m}_j)$。自监督预训练损失定义为平滑 $L_1$ 隐空间距离：

$$
\mathcal{L}_{\text{JEPA}} = \frac{1}{|\mathcal{M}_t|} \sum_{j \in \mathcal{M}_t} \left\| \text{LayerNorm}(\hat{\mathbf{s}}_j) - \text{sg}\left(\text{LayerNorm}(\mathbf{s}_j)\right) \right\|_2^2 \tag{3-3}
$$

其中 $\text{sg}(\cdot)$ 表示停止梯度操作。目标编码器权重 $\bar{\theta}$ 按式 (3-4) 经指数移动平均（EMA）更新：

$$
\bar{\theta}_{t+1} = \tau_t \bar{\theta}_t + (1 - \tau_t) \theta_t \tag{3-4}
$$

为进一步约束隐空间特征具备物理单调性，在微调阶段引入容量单调正则项与状态转移矩阵约束，将相邻循环 $k$ 与 $k+1$ 的退化动态建模为线性近似系统：

$$
\begin{bmatrix} \text{SOH}_{k+1} \\ R_{k+1} \end{bmatrix} = \begin{bmatrix} 1 - \alpha_k & 0 \\ \gamma_k & 1 + \beta_k \end{bmatrix} \begin{bmatrix} \text{SOH}_k \\ R_k \end{bmatrix} + \begin{bmatrix} \omega_1 \\ \omega_2 \end{bmatrix} \tag{3-5}
$$

## 3.3 联合优化目标与训练算法

下游 SOH 回归微调阶段将自监督预训练得到的编码器冻结前两层，后四层配合轻量注意力池化回归头联合微调。总损失函数结合 Huber 回归损失与单调趋势惩罚项：

$$
\mathcal{L}_{\text{total}} = \mathcal{L}_{\text{Huber}}(\hat{y}, y; \delta) + \lambda_1 \frac{1}{B} \sum_{i=1}^{B} \max(0, \hat{y}_{i,k+1} - \hat{y}_{i,k} - \epsilon) + \lambda_2 \|\theta\|_2^2 \tag{3-6}
$$

其中 $\delta = 0.015$ 控制对异常离群采样的鲁棒性，容差 $\epsilon = 0.004$ 允许电池在静置后出现微弱的容量恢复效应（Capacity Regeneration）。核心训练步实现见代码清单 3-1。

```python
def jepa_train_step(x, mask_ctx, mask_tgt, ctx_enc, tgt_enc, predictor, tau):
    # 1. 目标编码器无梯度前向，获得归一化隐空间目标
    with torch.no_grad():
        s_tgt = F.layer_norm(tgt_enc(x), (x.size(-1),))
    # 2. 上下文编码器仅编码可见片段，由预测器推断掩码目标表征
    z_ctx = ctx_enc(x, mask=mask_ctx)
    s_hat = F.layer_norm(predictor(z_ctx, target_mask=mask_tgt), (x.size(-1),))
    loss = F.mse_loss(s_hat, s_tgt[mask_tgt])
    # 3. 反向更新上下文编码器与预测器，并 EMA 同步目标编码器
    loss.backward()
    update_ema(tgt_enc, ctx_enc, decay=tau)
    return float(loss.item())
```

# 第4章 实验结果分析与消融评测

## 4.1 评价指标定义

为客观衡量模型在不同测试集上的估计偏差与极端误差风险，本文采用均方根误差（RMSE）、平均绝对误差（MAE）、决定系数（$R^2$）以及最大绝对误差（MaxAE）四项指标进行联合评价：

$$
\text{RMSE} = \sqrt{\frac{1}{N}\sum_{i=1}^{N}(\hat{y}_i - y_i)^2}, \quad \text{MAE} = \frac{1}{N}\sum_{i=1}^{N}|\hat{y}_i - y_i| \tag{4-1}
$$

$$
R^2 = 1 - \frac{\sum_{i=1}^{N}(\hat{y}_i - y_i)^2}{\sum_{i=1}^{N}(y_i - \bar{y})^2} \tag{4-2}
$$

## 4.2 多模型主基准对比实验

在完全一致的 5 折分组交叉验证划分与相同数据预处理条件下，将本文 TS-JEPA 与 5 类主流基线模型（GPR、XGBoost、BiLSTM、PatchTST、iTransformer）进行全面对比，汇总结果如表 4-1 及图 4-1 所示。

| 模型名称 | LFP RMSE (%) | NCM RMSE (%) | NCA RMSE (%) | 综合 RMSE (%) | 综合 MAE (%) | 决定系数 $R^2$ |
| --- | --- | --- | --- | --- | --- | --- |
| GPR | 2.28 ± 0.19 | 2.54 ± 0.24 | 2.41 ± 0.22 | 2.41 ± 0.22 | 1.85 | 0.912 |
| XGBoost | 1.94 ± 0.16 | 2.21 ± 0.21 | 2.09 ± 0.19 | 2.08 ± 0.19 | 1.56 | 0.935 |
| BiLSTM | 1.72 ± 0.15 | 1.98 ± 0.18 | 1.88 ± 0.17 | 1.86 ± 0.17 | 1.38 | 0.948 |
| PatchTST | 1.31 ± 0.12 | 1.51 ± 0.15 | 1.44 ± 0.14 | 1.42 ± 0.14 | 1.04 | 0.969 |
| iTransformer | 1.26 ± 0.11 | 1.42 ± 0.13 | 1.37 ± 0.12 | 1.35 ± 0.12 | 0.98 | 0.973 |
| TS-JEPA (Ours) | 0.86 ± 0.07 | 0.99 ± 0.09 | 0.97 ± 0.08 | 0.94 ± 0.08 | 0.67 | 0.986 |
Table: 表 4-1 5 折跨电芯交叉验证下各模型在不同化学体系上的 SOH 估计性能对比

![图 4-1 5-Fold 交叉验证下各基线模型 SOH 估计误差对比](assets/fig2_model_benchmark.png)

从表 4-1 可以清晰看出，TS-JEPA 在三种正极化学体系上均取得了显著领先优势：综合 RMSE 由强基线 iTransformer 的 1.35% 进一步下降至 0.94%，标准差收窄至 ±0.08%，表明自监督隐空间表征不仅提升了绝对预测精度，更大幅改善了跨折估计稳定性。

## 4.3 跨实验室迁移与消融实验

为了检验模型面对实验室设备偏移与充电协议变更时的鲁棒性，我们在 CALB、MATR、RWTH、SNL 与 XJTU 五个独立数据源之间开展了成对域迁移测试（每对任务仅开放目标域 5% 电芯用于微调），迁移误差矩阵如图 4-2 所示。

![图 4-2 跨数据集迁移 RMSE (%) 热力图](assets/fig3_domain_heatmap.png)

为验证各核心组件的有效性，本文进一步设计了 5 组控制变量消融实验，结果列于表 4-2。

| 消融配置 | 隐空间预测 | EMA 动量更新 | 单调正则项 | 综合 RMSE (%) | 跨域平均 RMSE (%) | 相对退化 |
| --- | --- | --- | --- | --- | --- | --- |
| 完整 TS-JEPA | 是 | 是 | 是 | 0.94 | 1.31 | 基准 |
| 替换为像素级 MAE 重构 | 否 | 否 | 是 | 1.27 | 1.74 | +35.1% |
| 移除自监督预训练（纯监督） | 否 | 否 | 是 | 1.39 | 1.96 | +47.9% |
| 固定 $\tau=0.99$ 无余弦退火 | 是 | 部分 | 是 | 1.08 | 1.46 | +14.9% |
| 移除容量单调物理正则项 | 是 | 是 | 否 | 1.05 | 1.42 | +11.7% |
Table: 表 4-2 TS-JEPA 关键模块消融实验结果对比

消融实验证实：（1）用像素级波形重构替代隐空间预测后，跨域 RMSE 恶化 35.1%，印证了原始信号高频噪声会误导编码器学习非本质特征；（2）移除预训练直接端到端监督训练时，跨域误差飙升至 1.96%，说明自监督预训练是缓解稀缺标注瓶颈的核心驱动力。

## 4.4 残差分布与尾部误差诊断

图 4-3 展示了 TS-JEPA 在测试集上的预测散点分布及估计残差直方图。可以看到，95% 以上样本的预测残差严格落在 $[-1.8\%, +1.8\%]$ 区间内，残差分布近似零均值高斯分布（偏度 $-0.04$），未在低 SOH 老化晚期（75%–82%）出现系统性高估现象，满足车端安全预警的保守性要求。

![图 4-3 预测值与真实值散点分布及估计残差直方图](assets/fig4_scatter_residual.png)

# 第5章 端侧轻量化部署与工程验证

## 5.1 知识蒸馏与量化推理评测

面向车载域控制器（如 Orin-X 或中算力边缘 NPU）的实时性约束，本文采用教师-学生知识蒸馏框架，将 6 层教师编码器压缩为 2 层轻量化学生网络，并在 FP32、FP16 与 INT8 三种数值精度下实测了端侧吞吐与显存占用[^4]。量化缩放映射遵循对称量化公式：

$$
q(x) = \text{clip}\left(\text{round}\left(\frac{x}{s}\right), -128, 127\right), \quad s = \frac{\max(|x|)}{127} \tag{5-1}
$$

不同部署形态下的精度与时延权衡如表 5-1 所示。

| 部署版本 | 参数量 (M) | 模型体积 (MB) | 单次推理延迟 (ms) | 综合 RMSE (%) | 适用场景 |
| --- | --- | --- | --- | --- | --- |
| TS-JEPA 教师版 (FP32) | 5.42 | 21.7 | 14.8 | 0.94 | 云端大数据诊断平台 |
| TS-JEPA 教师版 (FP16) | 5.42 | 10.9 | 7.2 | 0.95 | 车端高算力域控 |
| TS-JEPA-Tiny 蒸馏版 (FP16) | 1.18 | 2.4 | 2.1 | 1.02 | 主流车载 BMS 域控 |
| TS-JEPA-Tiny 量化版 (INT8) | 1.18 | 1.3 | 1.1 | 1.06 | 低功耗边缘 MCU/DSP |
Table: 表 5-1 不同轻量化与量化部署方案的精度及推理时延评测

## 5.2 车端在线推理封装接口

为了保证模型在嵌入式 C++/Rust 运行时中的确定性内存占用，导出为静态输入形状的 ONNX 计算图后，可直接在车端推理循环中以零动态分配方式调用，参考封装代码如代码清单 5-1 所示。

```rust
pub struct SohEstimator {
    mean: [f32; 4],
    std: [f32; 4],
}

impl SohEstimator {
    pub fn normalize(&self, raw: &[[f32; 4]]) -> Vec<[f32; 4]> {
        raw.iter()
            .map(|row| {
                let mut out = [0.0f32; 4];
                for c in 0..4 {
                    out[c] = (row[c] - self.mean[c]) / (self.std[c] + 1e-6);
                }
                out
            })
            .collect()
    }
}
```

# 第6章 总结与展望

## 6.1 全文总结

本文针对动力电池健康状态估计中普遍存在的跨化学体系域偏移、非完整充电片段信息残缺及高质量标注样本稀缺三大挑战，提出了基于时序联合嵌入预测架构的跨域估计框架 TS-JEPA，完成了从多源数据治理、隐空间自监督预训练到端侧量化部署的闭环验证。主要结论如下：

1. 建立了覆盖 16 组 BatteryLife 公开循环数据集与真实车端片段的标准化数据治理与严格电芯级分组切分协议，有效消除了同类研究中常见的跨折信息泄漏。
2. 提出的 TS-JEPA 在隐空间中完成多尺度掩码预测并辅以物理单调正则约束，在 5 折交叉验证中取得 0.94% 综合 RMSE，显著优于传统机器学习及主流时序 Transformer 基线。
3. 通过教师-学生蒸馏与 INT8 量化，模型体积压缩至 1.3 MB、单次推理延迟降至 1.1 ms，精度损失仅 0.12 个百分点，具备直接工程化落地价值。

## 6.2 未来工作展望

后续研究可从三个方向继续深入：第一，引入电化学阻抗谱（EIS）与声发射等多模态传感信号，进一步提前捕捉早期析锂与内短路异常前兆；第二，探索联邦自监督持续学习机制，在保护车企隐私前提下实现车队级在线增量演化；第三，结合热失控物理机理模型，构建集 SOH 寿命预测与早期热安全预警于一体的统一电池基座模型。

# 参考文献

[1] SEVERSON K A, ATTIA P M, JIN N, et al. Data-driven prediction of battery cycle life before capacity degradation[J]. Nature Energy, 2019, 4(5): 383-391.
[2] WANG F, ZHI Z, ZHAO Z, et al. BatteryLife: A comprehensive dataset and benchmark for battery life prediction[C]//Proceedings of the ACM SIGKDD Conference on Knowledge Discovery and Data Mining, 2025: 1-12.
[3] ASSRAN M, DUVAL Q, MISRA I, et al. Self-supervised learning from images with a joint-embedding predictive architecture[C]//Proceedings of the IEEE/CVF Conference on Computer Vision and Pattern Recognition (CVPR), 2023: 15619-15629.
[4] NIE Y, NGUYEN N H, SINTHONG P, et al. A time series is worth 64 words: Long-term forecasting with transformers[C]//International Conference on Learning Representations (ICLR), 2023.
[5] LIU Y, HU T, ZHANG H, et al. iTransformer: Inverted transformers are effective for time series forecasting[C]//International Conference on Learning Representations (ICLR), 2024.
[6] 张剑波, 卢兰光, 李哲. 车用动力电池全生命周期安全与健康状态评估综述[J]. 汽车工程, 2023, 45(6): 912-928.
[7] 熊瑞, 孙逢春. 电动车辆锂离子动力电池状态估计与健康管理技术进展[J]. 机械工程学报, 2022, 58(14): 1-19.
[8] ZHU J, WANG Y, HUANG Y, et al. Data-driven capacity estimation of commercial lithium-ion batteries from voltage relaxation[J]. Nature Communications, 2022, 13(1): 2261.
[9] LI W, RENTEMEISTER M, BADE J, et al. Digital twin for battery systems: Cloud battery management system with online state-of-charge and state-of-health estimation[J]. Journal of Energy Storage, 2020, 30: 101557.
[10] DENG Z, XU L, LIU H, et al. Prognostics of battery capacity based on charging data and data-driven methods for on-road vehicles[J]. Applied Energy, 2023, 339: 120954.
[11] ROMAN D, SAXENA S, ROBU V, et al. Machine learning pipeline for battery state-of-health estimation[J]. Nature Machine Intelligence, 2021, 3(5): 447-456.
[12] CHEN Z, ZHAO H, SHU X, et al. Synthetic state of charge estimation for lithium-ion batteries based on long short-term memory network modeling and adaptive H-infinity filter[J]. Energy, 2021, 228: 120630.
[13] WANG Z, YUAN C, LI X. Lithium battery state-of-health estimation via differential thermal voltammetry with Gaussian process regression[J]. IEEE Transactions on Transportation Electrification, 2021, 7(1): 16-25.
[14] 欧阳明高, 冯旭宁, 韩雪冰, 等. 动力电池系统热失控机理与防控技术研究进展[J]. 清华大学学报(自然科学版), 2021, 61(10): 1031-1045.
[15] HU X, XU L, LIN X, et al. Battery lifetime prognostics[J]. Joule, 2020, 4(2): 310-346.

[^1]: 据国际能源署（IEA）《Global EV Outlook》统计，全球电动汽车保有量已突破 5,000 万辆，动力电池在役健康监测需求呈指数级增长。
[^2]: 实际车端充电统计显示，约 78% 的用户充电起始 SOC 位于 25%–55% 之间，仅不到 9% 的充电事件覆盖完整恒流-恒压区间。
[^3]: 随机按循环切分在公开基准上往往会人为低估 40%–65% 的测试集 RMSE，造成虚假高精度错觉。
[^4]: 推理延迟基于单线程 CPU/NPU 仿真基准测试测得，批量大小 Batch Size = 1，输入序列长度 L = 256。
