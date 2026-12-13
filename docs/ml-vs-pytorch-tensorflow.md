# Qu machine learning vs scikit-learn, PyTorch and TensorFlow

Snapshot 2026-12-05, master `d1dbd03b3`. **How each claim was checked:** "present"
means the name is in `builtins()` of the built engine (1399 names). It does *not*
mean the function was exercised or matches the other framework's numbers; only
rows marked **run** were run. "absent" means the name is not in `builtins()`
(a library function may still be composable from other builtins, see Notes).
Reference versions on the test box: torch 2.12 (CPU timings), TensorFlow/Keras 2.21,
scikit-learn 1.8.

## Tier 1: shallow / classical ML (scikit-learn territory)

| Capability | Qu | Note |
|---|---|---|
| Linear / ridge / lasso / elastic net / OLS | present: `ols_model`, `ridge_model`, `lasso_model`, `elastic_net_model` | `*_model` objects with fit/predict |
| Logistic regression, naive Bayes, SVM, kNN | present: `logistic_model`, `naive_bayes_model`, `svm_model`, `knn_model` | |
| Trees, random forest, gradient boosting, isolation forest | present: `tree_model`, `random_forest_model`, `gradient_boosting_model`, `isolation_forest` | no XGBoost/LightGBM-style GPU boosting |
| SHAP, LIME, partial dependence, permutation importance | present: `shap_values` (exact up to 8 columns, sampled beyond), `lime_explain`, `partial_dependence`, `permutation_importance` | no TreeSHAP fast path: tree models are explained through their predictions, so many columns and many rows are slow; no SHAP interaction values |
| Clustering | present: `kmeans_model`, `gmm_model`, `dbscan`, `agglomerative` | absent: spectral clustering, OPTICS |
| Dimensionality reduction | present: `pca_model`, `tsne` | absent: UMAP |
| Gaussian processes | present: `gaussian_process` | |
| Model selection / metrics | present: `cross_val`, `train_test_split`, `stratified_split`, `train_val_test_split`, `confusion_matrix`, `roc_auc`, `roc_curve`, `classification_report`, `precision`, `recall`, `f1`, `log_loss`, `grid_search`, `pipeline` | absent: random search |

Verdict: breadth is close to scikit-learn's core. Depth (solver options,
sparse input, sample weights, calibration) was not audited.

## Tier 2: feed-forward deep learning

| Capability | Qu | PyTorch / Keras |
|---|---|---|
| Layers | `dense_layer`, `dropout_layer`, `sequential`, `mlp_classifier`, `quick_mlp` | far larger layer zoo |
| Activations | in `dense_layer`: `relu`, `leaky_relu`, `gelu`, `silu`, `tanh`, `sigmoid` (v0.4.28); `softmax` as a function | absent: ELU, softplus, GLU variants |
| Losses | `"mse"`, `"cross_entropy"` (index labels or one-hot, since v0.4.25), `"huber"`, `"bce"` (v0.4.28) | absent: NLL, cosine, focal, hinge |
| Optimizers | `sgd`, `adam`, `adamw`, `adamax`, `nadam`, `rmsprop`, `adagrad`, `adadelta`, `nesterov_sgd`; v0.4.34: `lion`, `radam`, `adabelief`, `lamb`, `ademamix`, `muon` | comparable set; absent: Sophia, Schedule-Free, SAM, Lookahead, Prodigy, Shampoo/SOAP |
| LR control | `lr_plateau`, `lr_adaptive`; `fit(schedule="cosine", warmup=)` (v0.4.31) | absent: step and one-cycle schedules |
| Autodiff | `grad`, `value_and_grad`, `jacobian`, `hessian`, `param`, `stop_grad`, `check_grads` | comparable core; Qu also has `hessian` built in |
| Training loop extras | `train_loop`; `.fit(batch_size=, shuffle=, clip_grad=)` (v0.4.28); `validation=`, `patience=`, `checkpoint=`, `verbose=` and file-backed `idx_dataset`, `binary_dataset`, `image_folder_dataset` (v0.4.31) | absent: mixed precision, background prefetch workers, user-written dataset classes, distributed training |

Verdict: the fundamentals and the usual training-loop controls work. These
v0.4.31 options apply to `sequential` models.

## Tier 3: convolutional and recurrent

| Capability | Qu (v0.4.28) | Note |
|---|---|---|
| Conv / pooling | `conv_layer`, `separable_conv_layer`, `maxpool_layer`, `avgpool_layer`, `global_avg_pool_layer` in `sequential(..., input=)` | no dilation, groups or transposed conv layers |
| Normalisation | `batchnorm_layer`, `layernorm_layer` | no group norm |
| Residual / classic nets | `residual_layer`; `vgg_net`, `resnet`, `xception_net` | small CIFAR-scale versions, no pretrained weights |
| Recurrent | `rnn_layer`, `gru_layer`, `lstm_layer` (last state or all states) | no bidirectional or packed sequences |

## Tier 4: attention and transformers

| Capability | Qu (v0.4.28) | PyTorch / TF |
|---|---|---|
| Embedding, positional encoding | `embedding_layer`, `positional_layer` (sinusoidal) | plus learned, RoPE |
| Transformer block | `transformer_layer(heads=, ff=, causal=)`, trainable | `nn.TransformerEncoderLayer` / Keras equivalent |
| Llama/Qwen decoder block | `qwen_layer(heads=, kv_heads=, ff=, rope_base=)` (RMSNorm, GQA, RoPE, SwiGLU), `rmsnorm_layer()` | Hugging Face `Qwen2DecoderLayer` (no KV cache, no pretrained weights) |
| Sequence classification | works (see the zoo example) | standard |
| Language modelling | `dense_layer(units, per_step=true)` gives a per-token head; a character-level model trains (**run**, below). No KV cache or tokenizer training here | standard |
| Pretrained models | `llm_load` present (not exercised here) | Hugging Face ecosystem |

Everything in tiers 3 and 4 is CPU only. Gradients are checked against finite
differences; forward outputs have not been compared number for number with
PyTorch.

## Infrastructure

| | Qu | PyTorch / TF |
|---|---|---|
| GPU | `gpu_matmul`, `device_used`, `gpu_probe_info` (matmul only) | full tensor/autograd on CUDA |
| Model I/O | `save_model`, `load_model`; `save_weights`, `load_weights` for layer models (v0.4.31, own format, architecture is rebuilt in code) | plus ONNX/SavedModel/TorchScript export (absent in Qu) |
| Interop | `backend="pytorch"` per-call fit (dense+relu only, mse/cross_entropy, sgd/adam), optional libtorch engine | n/a |

## Measured: small MLP training speed (**run**)

2000 x 20 random features, XOR-like binary target, layers 20-64-64-2, full-batch
Adam lr 0.01, 100 epochs, cross-entropy, CPU only, shared machine so +-30% noise.

| Framework | seconds (3 runs) | final loss |
|---|---|---|
| Qu 0.4.x release | 1.02, 0.99, 0.96 | 0.0013 |
| PyTorch 2.12 CPU | 1.91, 1.31, 0.91 | 0.00015 |
| Keras 2.21 CPU (`fit`, batch 2000) | 4.9, 5.0, 5.9 | 0.0003-0.0007 |

At this size Qu is on par with PyTorch and ahead of Keras (whose per-`fit`
overhead dominates). This says nothing about large models, GPU training or
minibatch workloads, where PyTorch/TF's kernels and CUDA backend win by orders
of magnitude. Final losses differ because the initialisations differ; this is
a speed comparison, not an accuracy one.

## Measured: the three examples (**run**, 2026-12-08, release build, CPU)

Scripts are in `example_codes/deep_learning/`. Shared 16-thread machine.

| Example | Result | Time per epoch |
|---|---|---|
| `mnist.qu` (CNN) | 98.77% test accuracy after 3 epochs | about 8 s |
| `cats_vs_dogs.qu` (CIFAR-10 cat and dog classes) | 79.75% on 2000 unseen images after 12 epochs | about 17-23 s |
| `char_transformer.qu` | held-out loss 2.485 (uniform guess 4.575), next-character accuracy 0.393 | about 4.5 s |

On the same cats-and-dogs CNN, PyTorch on CPU took 1.7 s per epoch with 8
threads and 3.8 s with 1.

Since then (v0.4.31) convolution uses the matrix-multiply kernel and batch
normalisation was rewritten: a layer-engine benchmark of one training batch
went from about 205 ms to 65-85 ms. The epoch times above have not been
re-measured on an idle machine, so no new ratio against PyTorch is claimed.

## Reinforcement learning (v0.4.31)

Tabular `q_learning` and `sarsa`; `dqn`, `ppo` and `reinforce` on user-written
environments (`rl_env`). On CartPole (**run**) PPO reached 500 of 500 steps;
DQN reached 125 to 335 over four seeds. Not available: continuous actions,
parallel environments, SAC/TD3, an environment library such as Gymnasium.

## Hyperparameter search (v0.4.34)

`tune` with a TPE sampler and `grid_search`, compared with Optuna: no pruning
of unpromising trials, no parallel or distributed trials, no multi-objective
search, no CMA-ES or Gaussian-process samplers, no stored studies.

## What to build next, in order of payoff

1. Faster layers still: 32-bit floats, less copying between layers.
2. GPU training for the native layers.
3. Compare forward outputs of each layer number for number with PyTorch.
4. NLL/hinge losses, ELU/softplus.
